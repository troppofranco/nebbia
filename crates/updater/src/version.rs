// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nebbia versions: the Firefox version it is built on, then the Nebbia
//! release number for that Firefox version, e.g. `161.0.1-2`. Release tags
//! are the version with a `v` in front.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};

#[derive(Debug, Clone)]
pub struct Version {
    firefox: Vec<u64>,
    release: u64,
}

impl FromStr for Version {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let s = s.trim();
        let (firefox, release) = s
            .split_once('-')
            .with_context(|| format!("version {s:?} has no Nebbia release number (161.0.1-1)"))?;
        let firefox = firefox
            .split('.')
            .map(|part| {
                ensure!(
                    !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()),
                    "version {s:?}: {part:?} is not a number"
                );
                Ok(part.parse()?)
            })
            .collect::<Result<Vec<u64>>>()?;
        ensure!(
            (2..=4).contains(&firefox.len()),
            "version {s:?}: expected 2 to 4 numbers before the dash"
        );
        if !release.chars().all(|c| c.is_ascii_digit()) || release.is_empty() {
            bail!("version {s:?}: release {release:?} is not a number");
        }
        Ok(Self {
            firefox,
            release: release.parse()?,
        })
    }
}

impl Version {
    /// Parses a release tag: the version with a leading `v`.
    pub fn from_tag(tag: &str) -> Result<Self> {
        tag.strip_prefix('v')
            .with_context(|| format!("tag {tag:?} does not start with v"))?
            .parse()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let len = self.firefox.len().max(other.firefox.len());
        let part = |v: &Self, i: usize| v.firefox.get(i).copied().unwrap_or(0);
        (0..len)
            .map(|i| part(self, i).cmp(&part(other, i)))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
            .then(self.release.cmp(&other.release))
    }
}

// Equality follows the ordering: 161.0 and 161.0.0 are the same version.
impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.firefox.iter().map(u64::to_string).collect();
        write!(f, "{}-{}", parts.join("."), self.release)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    #[test]
    fn orders_versions() {
        assert!(v("161.0.1-1") < v("161.0.1-2"));
        assert!(v("161.0.1-9") < v("161.0.2-1"));
        assert!(v("161.0-3") < v("161.0.1-1"));
        assert!(v("161.0-1") == v("161.0.0-1"));
        assert!(v("161.0.1-1") < v("162.0-1"));
        assert!(v("99.0-1") < v("161.0-1"));
    }

    #[test]
    fn round_trips() {
        assert_eq!(v("161.0.1-2").to_string(), "161.0.1-2");
        assert_eq!(Version::from_tag("v161.0.1-2").unwrap(), v("161.0.1-2"));
    }

    #[test]
    fn rejects_bad_versions() {
        for bad in [
            "161.0.1",
            "161-1",
            "161.0.1-",
            "161.a-1",
            "1.2.3.4.5-1",
            "v161.0-1",
            "161.0-1b",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
        assert!(Version::from_tag("161.0-1").is_err());
    }
}
