// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A minimal logging HTTP proxy on 127.0.0.1.
//!
//! It records the target of every request (the host of a `CONNECT`, or of
//! an absolute `http://` URL) and either forwards the connection or answers
//! 502. TLS is never inspected: only host names are seen, which is all the
//! audit needs.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};

const MAX_HEAD: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HEAD_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub host: String,
    pub port: u16,
}

pub struct Proxy {
    port: u16,
    log: Arc<Mutex<Vec<Request>>>,
}

impl Proxy {
    /// Starts listening on an ephemeral loopback port. With `forward`
    /// false, every request is logged and refused with 502, so nothing
    /// leaves the machine. The listener lives until the process exits.
    pub fn start(forward: bool) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).context("binding the proxy")?;
        let port = listener.local_addr()?.port();
        let log: Arc<Mutex<Vec<Request>>> = Arc::default();
        let shared = Arc::clone(&log);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                let log = Arc::clone(&shared);
                thread::spawn(move || {
                    let _ = handle(stream, &log, forward);
                });
            }
        });
        Ok(Self { port, log })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns and clears the requests seen so far.
    pub fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *self.log.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

fn handle(mut client: TcpStream, log: &Mutex<Vec<Request>>, forward: bool) -> io::Result<()> {
    client.set_read_timeout(Some(HEAD_TIMEOUT))?;
    let (head, rest) = read_head(&mut client)?;
    let Some(request) = parse_request_line(&head) else {
        return client.write_all(b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
    };
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(request.clone());

    const REFUSED: &[u8] =
        b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    if !forward {
        return client.write_all(REFUSED);
    }
    let Ok(mut upstream) = connect(&request.host, request.port) else {
        return client.write_all(REFUSED);
    };
    client.set_read_timeout(None)?;
    if request.method == "CONNECT" {
        client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    } else {
        // One request per connection: a kept-alive client connection could
        // otherwise carry requests for other hosts to this upstream, unseen.
        upstream.write_all(close_connection(&head).as_bytes())?;
    }
    upstream.write_all(&rest)?;
    splice(client, upstream)
}

/// Reads up to the end of the request head. Returns the head (including
/// the blank line) and any bytes read past it.
fn read_head(stream: &mut TcpStream) -> io::Result<(String, Vec<u8>)> {
    let mut buf = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = buf.split_off(end + 4);
            let head = String::from_utf8(buf).map_err(|_| io::ErrorKind::InvalidData)?;
            return Ok((head, rest));
        }
        if buf.len() > MAX_HEAD {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
}

/// Parses `CONNECT host:port HTTP/1.1` or `GET http://host[:port]/… HTTP/1.1`.
pub fn parse_request_line(head: &str) -> Option<Request> {
    let line = head.lines().next()?;
    let mut parts = line.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !version.starts_with("HTTP/1.") {
        return None;
    }
    let (authority, default_port) = if method == "CONNECT" {
        (target, None)
    } else {
        let rest = target.strip_prefix("http://")?;
        (rest.split(['/', '?', '#']).next()?, Some(80))
    };
    let (host, port) = split_host_port(authority, default_port)?;
    Some(Request {
        method: method.to_owned(),
        host: host.to_ascii_lowercase(),
        port,
    })
}

fn split_host_port(authority: &str, default_port: Option<u16>) -> Option<(&str, u16)> {
    if authority.contains('@') || authority.is_empty() {
        return None;
    }
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (host, after) = v6.split_once(']')?;
        (host, after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    let port = match port {
        Some(p) => p.parse().ok()?,
        None => default_port?,
    };
    (!host.is_empty()).then_some((host, port))
}

/// Drops hop-by-hop connection headers and asks for `Connection: close`.
fn close_connection(head: &str) -> String {
    let mut out = String::new();
    for line in head.split("\r\n").filter(|l| !l.is_empty()) {
        let name = line.split(':').next().unwrap_or("").trim();
        if name.eq_ignore_ascii_case("connection")
            || name.eq_ignore_ascii_case("proxy-connection")
            || name.eq_ignore_ascii_case("keep-alive")
        {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    out
}

fn connect(host: &str, port: u16) -> io::Result<TcpStream> {
    let addrs: Vec<_> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![(ip, port).into()],
        Err(_) => (host, port).to_socket_addrs()?.collect(),
    };
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Copies both directions until each side closes.
fn splice(client: TcpStream, upstream: TcpStream) -> io::Result<()> {
    let (mut client_r, mut upstream_w) = (client.try_clone()?, upstream.try_clone()?);
    let up = thread::spawn(move || {
        let _ = io::copy(&mut client_r, &mut upstream_w);
        let _ = upstream_w.shutdown(Shutdown::Write);
    });
    let (mut upstream_r, mut client_w) = (upstream, client);
    let _ = io::copy(&mut upstream_r, &mut client_w);
    let _ = client_w.shutdown(Shutdown::Write);
    let _ = up.join();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(method: &str, host: &str, port: u16) -> Option<Request> {
        Some(Request {
            method: method.into(),
            host: host.into(),
            port,
        })
    }

    #[test]
    fn parses_request_lines() {
        assert_eq!(
            parse_request_line("CONNECT Example.com:443 HTTP/1.1\r\n\r\n"),
            req("CONNECT", "example.com", 443)
        );
        assert_eq!(
            parse_request_line("GET http://a.test/x?y HTTP/1.1\r\n"),
            req("GET", "a.test", 80)
        );
        assert_eq!(
            parse_request_line("POST http://a.test:8080 HTTP/1.1\r\n"),
            req("POST", "a.test", 8080)
        );
        assert_eq!(
            parse_request_line("CONNECT [::1]:443 HTTP/1.1\r\n"),
            req("CONNECT", "::1", 443)
        );
        assert_eq!(parse_request_line("GET /relative HTTP/1.1\r\n"), None);
        assert_eq!(parse_request_line("CONNECT a.test HTTP/1.1\r\n"), None);
        assert_eq!(
            parse_request_line("CONNECT u@a.test:443 HTTP/1.1\r\n"),
            None
        );
    }

    #[test]
    fn forces_connection_close() {
        let head = "GET http://a.test/ HTTP/1.1\r\nHost: a.test\r\nProxy-Connection: keep-alive\r\nConnection: keep-alive\r\n\r\n";
        assert_eq!(
            close_connection(head),
            "GET http://a.test/ HTTP/1.1\r\nHost: a.test\r\nConnection: close\r\n\r\n"
        );
    }

    #[test]
    fn logs_and_refuses_without_forwarding() {
        let proxy = Proxy::start(false).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", proxy.port())).unwrap();
        s.write_all(b"CONNECT blocked.test:443 HTTP/1.1\r\nHost: blocked.test:443\r\n\r\n")
            .unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 502"));
        assert_eq!(proxy.take(), [req("CONNECT", "blocked.test", 443).unwrap()]);
        assert!(proxy.take().is_empty());
    }

    #[test]
    fn forwards_to_upstream() {
        let upstream = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = upstream.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut s, _) = upstream.accept().unwrap();
            let mut buf = [0; 5];
            s.read_exact(&mut buf).unwrap();
            s.write_all(b"pong:").unwrap();
            s.write_all(&buf).unwrap();
        });
        let proxy = Proxy::start(true).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", proxy.port())).unwrap();
        s.write_all(format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\nhello").as_bytes())
            .unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        server.join().unwrap();
        assert_eq!(
            answer,
            "HTTP/1.1 200 Connection established\r\n\r\npong:hello"
        );
    }
}
