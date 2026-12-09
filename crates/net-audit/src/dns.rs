// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Host names that Gecko resolved itself, read from its DNS resolver log.
//!
//! With an HTTP proxy configured, Gecko leaves name resolution of proxied
//! requests to the proxy. A name in this log therefore means a connection
//! (or a DNS prefetch) that did not go through the proxy.
//!
//! The browser is started with `MOZ_LOG=nsHostResolver:5`; every lookup is
//! logged as `Resolving host [<name>]<origin suffix>…`
//! (netwerk/dns/nsHostResolver.cpp).

use std::fs;
use std::net::IpAddr;
use std::path::Path;

use anyhow::Result;

pub const MOZ_LOG: &str = "nsHostResolver:5";
const MARKER: &str = "Resolving host [";

/// Names resolved in one log text, in order, without IP literals and
/// `localhost`.
pub fn resolved_hosts(log: &str) -> Vec<String> {
    log.lines()
        .filter_map(|line| {
            let rest = &line[line.find(MARKER)? + MARKER.len()..];
            let host = rest[..rest.find(']')?].trim().to_ascii_lowercase();
            let bare = host.trim_start_matches('[').trim_end_matches(']');
            let skip = host.is_empty() || host == "localhost" || bare.parse::<IpAddr>().is_ok();
            (!skip).then_some(host)
        })
        .collect()
}

/// Names resolved in every log file of `dir` (one per process).
pub fn resolved_hosts_in(dir: &Path) -> Result<Vec<String>> {
    let mut hosts = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let is_log = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("dns-"));
        if is_log && path.is_file() {
            let bytes = fs::read(&path)?;
            hosts.extend(resolved_hosts(&String::from_utf8_lossy(&bytes)));
        }
    }
    Ok(hosts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_names() {
        let log = "\
[Parent 1: Main Thread]: D/nsHostResolver Resolving host [Example.COM]<> type 0. [this=0x1]
[Parent 1: Main Thread]: D/nsHostResolver Resolving host [127.0.0.1]<> type 0. [this=0x1]
[Parent 1: Main Thread]: D/nsHostResolver Resolving host [localhost]<> type 0. [this=0x1]
[Parent 1: Main Thread]: D/nsHostResolver Resolving host [::1]<> type 0. [this=0x1]
[Parent 1: Main Thread]: D/nsHostResolver something else
[Socket 2: DNS]: D/nsHostResolver Resolving host [push.test]<^privateBrowsingId=1> - bypassing cache type 0. [this=0x2]
";
        assert_eq!(resolved_hosts(log), ["example.com", "push.test"]);
    }
}
