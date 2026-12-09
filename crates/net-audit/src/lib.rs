// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! net-audit: lists the hosts a browser build contacts on its own, with
//! nobody using it, and checks them against an allowlist.
//!
//! The browser runs headless with a throwaway profile whose `user.js`
//! points every connection at a local logging proxy ([`proxy`]). Gecko's
//! DNS resolver log ([`dns`]) catches anything that bypasses the proxy.
//! Two scenarios run: a first start on a new profile, then a restart.
//!
//! Limits: only what happens while idle for the given time is seen (daily
//! timers, for instance, are not); UDP traffic other than DNS (WebRTC,
//! HTTP/3) is not proxied, but needs a name lookup that the resolver log
//! shows.

pub mod allowlist;
pub mod dns;
pub mod proxy;

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use rustix::process::{Pid, Signal, kill_process_group};

use crate::allowlist::Allowlist;
use crate::proxy::Proxy;

pub struct Options {
    /// The browser executable (`dist/bin/nebbia` or `dist/bin/firefox`).
    pub binary: PathBuf,
    /// How long each scenario runs.
    pub duration: Duration,
    /// Forward connections (realistic) or refuse them all (offline).
    pub forward: bool,
}

/// How a host was seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Via {
    /// Through the proxy, as the browser was told.
    Proxy,
    /// Resolved by the browser itself: the connection bypassed the proxy.
    Dns,
}

#[derive(Debug, Default)]
pub struct Seen {
    pub count: usize,
    pub via: BTreeSet<Via>,
    pub scenarios: BTreeSet<&'static str>,
    pub ports: BTreeSet<u16>,
}

/// Every host contacted, by name.
pub type Observations = BTreeMap<String, Seen>;

const SCENARIOS: &[&str] = &["first-run", "restart"];

/// Runs every scenario and returns what was contacted.
pub fn observe(opts: &Options) -> Result<Observations> {
    ensure!(
        opts.binary.is_file(),
        "{} not found: build the browser first",
        opts.binary.display()
    );
    let proxy = Proxy::start(opts.forward)?;
    let work = tempfile::Builder::new().prefix("net-audit-").tempdir()?;
    let profile = work.path().join("profile");
    fs::create_dir(&profile)?;
    fs::write(profile.join("user.js"), user_js(proxy.port()))?;

    let mut seen = Observations::new();
    for &scenario in SCENARIOS {
        let logs = work.path().join(scenario);
        fs::create_dir(&logs)?;
        eprintln!(
            "net-audit: {scenario}: running {} for {}s",
            opts.binary.display(),
            opts.duration.as_secs()
        );
        run_browser(&opts.binary, &profile, &logs, opts.duration)?;
        for request in proxy.take() {
            let entry = seen.entry(request.host).or_default();
            entry.count += 1;
            entry.via.insert(Via::Proxy);
            entry.scenarios.insert(scenario);
            entry.ports.insert(request.port);
        }
        for host in dns::resolved_hosts_in(&logs)? {
            let entry = seen.entry(host).or_default();
            entry.count += 1;
            entry.via.insert(Via::Dns);
            entry.scenarios.insert(scenario);
        }
    }
    Ok(seen)
}

/// Prefs of the throwaway profile: send everything through the proxy and
/// never fall back to a direct connection. Nothing else is changed, so the
/// build's own defaults are what gets audited.
fn user_js(port: u16) -> String {
    format!(
        "// Written by net-audit.\n\
         user_pref(\"network.proxy.type\", 1);\n\
         user_pref(\"network.proxy.http\", \"127.0.0.1\");\n\
         user_pref(\"network.proxy.http_port\", {port});\n\
         user_pref(\"network.proxy.ssl\", \"127.0.0.1\");\n\
         user_pref(\"network.proxy.ssl_port\", {port});\n\
         user_pref(\"network.proxy.no_proxies_on\", \"\");\n\
         user_pref(\"network.proxy.failover_direct\", false);\n"
    )
}

fn run_browser(binary: &Path, profile: &Path, logs: &Path, duration: Duration) -> Result<()> {
    let output = File::create(logs.join("browser-output.txt"))?;
    let mut child = Command::new(binary)
        .args(["--headless", "--new-instance", "--profile"])
        .arg(profile)
        .arg("about:blank")
        .env("MOZ_LOG", dns::MOZ_LOG)
        .env("MOZ_LOG_FILE", logs.join("dns-%PID"))
        .env("MOZ_NEW_INSTANCE", "1")
        .stdout(output.try_clone()?)
        .stderr(output)
        // Own process group, so content processes are stopped with it.
        .process_group(0)
        .spawn()
        .with_context(|| format!("starting {}", binary.display()))?;
    let start = Instant::now();
    while start.elapsed() < duration {
        if let Some(status) = child.try_wait()? {
            anyhow::bail!(
                "the browser exited after {}s ({status}); see {}",
                start.elapsed().as_secs(),
                logs.join("browser-output.txt").display()
            );
        }
        thread::sleep(Duration::from_millis(500));
    }
    stop(&mut child)
}

/// SIGTERM to the whole group (Gecko shuts down cleanly on it), SIGKILL
/// if it is still there after 20 seconds.
fn stop(child: &mut Child) -> Result<()> {
    let group = Pid::from_child(child);
    let _ = kill_process_group(group, Signal::TERM);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if child.try_wait()?.is_some() {
            // Let the other processes of the group finish too.
            thread::sleep(Duration::from_secs(2));
            let _ = kill_process_group(group, Signal::KILL);
            return Ok(());
        }
        thread::sleep(Duration::from_millis(200));
    }
    let _ = kill_process_group(group, Signal::KILL);
    child.wait()?;
    Ok(())
}

pub struct Report {
    pub lines: Vec<String>,
    pub not_allowed: usize,
}

/// Formats the observations as a Markdown table and counts the hosts that
/// the allowlist does not cover.
pub fn report(seen: &Observations, allowlist: &Allowlist) -> Report {
    let mut lines = vec![
        "| Host | Via | Scenarios | Ports | Count | Allowed by |".to_owned(),
        "|---|---|---|---|---|---|".to_owned(),
    ];
    let mut not_allowed = 0;
    for (host, s) in seen {
        let via: Vec<_> = s
            .via
            .iter()
            .map(|v| match v {
                Via::Proxy => "proxy",
                Via::Dns => "dns",
            })
            .collect();
        let scenarios: Vec<_> = s.scenarios.iter().copied().collect();
        let ports: Vec<_> = s.ports.iter().map(u16::to_string).collect();
        let allowed = match allowlist.matching(host) {
            Some((entry, reason)) => format!("`{entry}`: {reason}"),
            None => {
                not_allowed += 1;
                "**NOT ALLOWED**".to_owned()
            }
        };
        lines.push(format!(
            "| {host} | {} | {} | {} | {} | {allowed} |",
            via.join(", "),
            scenarios.join(", "),
            ports.join(", "),
            s.count
        ));
    }
    Report { lines, not_allowed }
}

/// Allowlist entries that matched nothing in this run.
pub fn unused_entries<'a>(seen: &Observations, allowlist: &'a Allowlist) -> Vec<&'a str> {
    let used: BTreeSet<&str> = seen
        .keys()
        .filter_map(|h| allowlist.matching(h).map(|(entry, _)| entry))
        .collect();
    allowlist.entries().filter(|e| !used.contains(e)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_flags_unlisted_hosts() {
        let list = Allowlist::parse("a.test needed\n*.cdn.test lists\nold.test gone\n").unwrap();
        let mut seen = Observations::new();
        for (host, via) in [
            ("a.test", Via::Proxy),
            ("x.cdn.test", Via::Proxy),
            ("evil.test", Via::Dns),
        ] {
            let s = seen.entry(host.to_owned()).or_default();
            s.count = 1;
            s.via.insert(via);
            s.scenarios.insert("first-run");
        }
        let r = report(&seen, &list);
        assert_eq!(r.not_allowed, 1);
        assert!(
            r.lines
                .iter()
                .any(|l| l.starts_with("| evil.test | dns |") && l.contains("NOT ALLOWED"))
        );
        assert_eq!(unused_entries(&seen, &list), ["old.test"]);
    }

    #[test]
    fn user_js_sends_everything_to_the_proxy() {
        let js = user_js(4242);
        assert!(js.contains("\"network.proxy.ssl_port\", 4242"));
        assert!(js.contains("\"network.proxy.failover_direct\", false"));
    }
}
