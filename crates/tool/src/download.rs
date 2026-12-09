// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! HTTPS download restricted to an allowlist of hosts.
//!
//! Redirects are followed by hand so that every hop is checked against the
//! allowlist, not only the first URL.

use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use ureq::http::Uri;

use crate::hash;

const MAX_REDIRECTS: usize = 5;

/// Checks that `url` is HTTPS on the default port, has no user info and
/// points to one of `allowed_hosts`.
pub fn check_url(url: &str, allowed_hosts: &[&str]) -> Result<()> {
    let uri: Uri = url
        .parse()
        .with_context(|| format!("invalid URL {url:?}"))?;
    ensure!(
        uri.scheme_str() == Some("https"),
        "{url}: only https is allowed"
    );
    let authority = uri.authority().context("URL has no host")?;
    ensure!(
        !authority.as_str().contains('@'),
        "{url}: user info is not allowed"
    );
    ensure!(
        matches!(authority.port_u16(), None | Some(443)),
        "{url}: non-default port"
    );
    ensure!(
        allowed_hosts.contains(&authority.host()),
        "{url}: host {} is not in the allowlist {allowed_hosts:?}",
        authority.host()
    );
    Ok(())
}

/// Resolves a `Location` header against the URL that returned it. Only
/// absolute HTTPS URLs and absolute paths are accepted.
fn resolve_location(current: &str, location: &str) -> Result<String> {
    if location.starts_with("https://") {
        return Ok(location.to_owned());
    }
    if location.starts_with('/') && !location.starts_with("//") {
        let uri: Uri = current.parse()?;
        let authority = uri.authority().context("URL has no host")?;
        return Ok(format!("https://{authority}{location}"));
    }
    bail!("unsupported redirect target {location:?}")
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .user_agent(concat!("nb-tool/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Makes sure `path` holds the file at `url` with SHA-256 `sha256`: a
/// cached copy with the right hash is reused, anything else is replaced by a
/// fresh download, which is kept only if its hash matches.
pub fn fetch_verified(url: &str, allowed_hosts: &[&str], sha256: &str, path: &Path) -> Result<()> {
    let name = path
        .file_name()
        .context("download target has no file name")?
        .to_string_lossy()
        .into_owned();
    if path.is_file() {
        eprintln!("Verifying cached {name}");
        if hash::sha256_file(path)? == sha256 {
            return Ok(());
        }
        eprintln!("  hash mismatch: discarding the cached copy");
        std::fs::remove_file(path)?;
    }
    let part = path.with_file_name(format!("{name}.part"));
    eprintln!("Downloading {url}");
    let got = match download(url, allowed_hosts, &part) {
        Ok(h) => h,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if got != sha256 {
        let _ = std::fs::remove_file(&part);
        bail!(
            "SHA-256 mismatch for {name}:\n  expected {sha256}\n  got      {got}\nThe file was deleted."
        );
    }
    std::fs::rename(&part, path)?;
    eprintln!("  SHA-256 verified: {got}");
    Ok(())
}

/// Downloads `url` to `dest` and returns the SHA-256 of what was written.
/// The caller decides whether the hash is acceptable.
pub fn download(url: &str, allowed_hosts: &[&str], dest: &Path) -> Result<String> {
    let agent = agent();
    let mut current = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        check_url(&current, allowed_hosts)?;
        let mut response = agent
            .get(&current)
            .call()
            .with_context(|| format!("GET {current}"))?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get("location")
                .context("redirect without Location header")?
                .to_str()
                .context("non-ASCII Location header")?;
            current = resolve_location(&current, location)?;
            eprintln!("  redirected to {current}");
            continue;
        }
        ensure!(status.is_success(), "GET {current}: HTTP {status}");
        let total = response.body().content_length();
        let reader = response.body_mut().as_reader();
        return write_hashed(reader, dest, total);
    }
    bail!("too many redirects for {url}")
}

fn write_hashed(mut reader: impl Read, dest: &Path, total: Option<u64>) -> Result<String> {
    let file = File::create(dest).with_context(|| format!("creating {}", dest.display()))?;
    let mut out = BufWriter::new(file);
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    let mut done: u64 = 0;
    let mut next_report: u64 = 0;
    loop {
        let n = reader.read(&mut buf).context("download interrupted")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])
            .with_context(|| format!("writing {}", dest.display()))?;
        done += n as u64;
        if done >= next_report {
            match total {
                Some(t) if t > 0 => {
                    eprintln!("  {:>3}%  {} / {} MiB", done * 100 / t, done >> 20, t >> 20)
                }
                _ => eprintln!("  {} MiB", done >> 20),
            }
            next_report = done + total.map_or(50 << 20, |t| (t / 10).max(1));
        }
    }
    if let Some(t) = total {
        ensure!(done == t, "download truncated: got {done} of {t} bytes");
    }
    let file = out.into_inner().context("flushing download")?;
    file.sync_all().context("syncing download")?;
    Ok(hash::finish(hasher))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOSTS: &[&str] = &["archive.mozilla.org"];

    #[test]
    fn url_allowlist() {
        assert!(check_url("https://archive.mozilla.org/pub/x", HOSTS).is_ok());
        assert!(check_url("https://archive.mozilla.org:443/pub/x", HOSTS).is_ok());
        assert!(check_url("http://archive.mozilla.org/pub/x", HOSTS).is_err());
        assert!(check_url("https://archive.mozilla.org:8443/pub/x", HOSTS).is_err());
        assert!(check_url("https://evil@archive.mozilla.org/pub/x", HOSTS).is_err());
        assert!(check_url("https://archive.mozilla.org.evil.example/x", HOSTS).is_err());
        assert!(check_url("https://ftp.mozilla.org/pub/x", HOSTS).is_err());
    }

    #[test]
    fn redirect_resolution() {
        let base = "https://archive.mozilla.org/pub/a";
        assert_eq!(
            resolve_location(base, "/pub/b").unwrap(),
            "https://archive.mozilla.org/pub/b"
        );
        assert_eq!(
            resolve_location(base, "https://other.example/x").unwrap(),
            "https://other.example/x"
        );
        assert!(resolve_location(base, "//other.example/x").is_err());
        assert!(resolve_location(base, "http://archive.mozilla.org/x").is_err());
        assert!(resolve_location(base, "relative/path").is_err());
    }

    #[test]
    fn detects_truncation() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("out");
        assert!(write_hashed(&b"abc"[..], &dest, Some(10)).is_err());
        assert_eq!(
            write_hashed(&b"abc"[..], &dest, Some(3)).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
