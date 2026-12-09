// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hosts the browser may contact on its own, each with the reason why.
//!
//! One entry per line: `<host> <reason>`. `*.example.com` matches any
//! subdomain of example.com, not example.com itself. `#` starts a comment.

use std::collections::BTreeMap;

use anyhow::{Result, ensure};

pub struct Allowlist {
    entries: BTreeMap<String, String>,
}

impl Allowlist {
    pub fn parse(text: &str) -> Result<Self> {
        let mut entries = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (host, reason) = line
                .split_once(char::is_whitespace)
                .map(|(h, r)| (h, r.trim()))
                .unwrap_or((line, ""));
            ensure!(
                !reason.is_empty(),
                "allowlist line {}: {host:?} has no reason",
                n + 1
            );
            let name = host.strip_prefix("*.").unwrap_or(host);
            ensure!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-".contains(c)),
                "allowlist line {}: invalid host {host:?}",
                n + 1
            );
            ensure!(
                entries.insert(host.to_owned(), reason.to_owned()).is_none(),
                "allowlist line {}: {host} is listed twice",
                n + 1
            );
        }
        Ok(Self { entries })
    }

    /// The entry that allows `host`, with its reason.
    pub fn matching(&self, host: &str) -> Option<(&str, &str)> {
        if let Some((k, r)) = self.entries.get_key_value(host) {
            return Some((k, r));
        }
        let mut parent = host;
        while let Some((_, rest)) = parent.split_once('.') {
            if let Some((k, r)) = self.entries.get_key_value(&format!("*.{rest}")) {
                return Some((k, r));
            }
            parent = rest;
        }
        None
    }

    pub fn entries(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_exact_and_wildcard() {
        let list =
            Allowlist::parse("# comment\na.example.org   reason one\n*.cdn.test  reason two\n")
                .unwrap();
        assert_eq!(
            list.matching("a.example.org"),
            Some(("a.example.org", "reason one"))
        );
        assert_eq!(list.matching("b.example.org"), None);
        assert_eq!(
            list.matching("x.y.cdn.test"),
            Some(("*.cdn.test", "reason two"))
        );
        assert_eq!(list.matching("cdn.test"), None);
    }

    #[test]
    fn rejects_bad_lines() {
        assert!(Allowlist::parse("host.test\n").is_err());
        assert!(Allowlist::parse("Host.test reason\n").is_err());
        assert!(Allowlist::parse("a.test r\na.test r\n").is_err());
        assert!(Allowlist::parse("*. reason\n").is_err());
    }
}
