// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Project layout and the pinned upstream version (`upstream.json`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use crate::download;

pub const UPSTREAM_FILE: &str = "upstream.json";

/// Hosts the Firefox source tarball may be downloaded from (redirects included).
pub const SOURCE_HOSTS: &[&str] = &["archive.mozilla.org"];

/// Contents of `upstream.json`: the Firefox release the patch set targets.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upstream {
    pub product: String,
    pub version: String,
    pub source: Source,
    /// Primary key fingerprint of "Mozilla Software Releases", which signs
    /// the `SHA256SUMS` file the pinned hash was taken from.
    pub release_key_fingerprint: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub url: String,
    /// Lowercase hex SHA-256 of the tarball.
    pub sha256: String,
}

impl Upstream {
    pub fn parse(text: &str) -> Result<Self> {
        let upstream: Upstream = serde_json::from_str(text).context("invalid upstream.json")?;
        upstream.validate()?;
        Ok(upstream)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.product == "firefox",
            "upstream.json: unsupported product {:?}",
            self.product
        );
        ensure!(
            !self.version.is_empty()
                && self
                    .version
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.'),
            "upstream.json: invalid version {:?}",
            self.version
        );
        ensure!(
            is_hex(&self.source.sha256, 64, false),
            "upstream.json: source.sha256 must be 64 lowercase hex characters"
        );
        ensure!(
            is_hex(&self.release_key_fingerprint, 40, true),
            "upstream.json: release_key_fingerprint must be 40 uppercase hex characters"
        );
        download::check_url(&self.source.url, SOURCE_HOSTS)
            .context("upstream.json: source.url is not allowed")?;
        let expected = format!("firefox-{}.source.tar.xz", self.version);
        ensure!(
            self.tarball_name() == expected,
            "upstream.json: source.url must end in {expected}"
        );
        Ok(())
    }

    /// File name of the source tarball, taken from the URL.
    pub fn tarball_name(&self) -> &str {
        self.source.url.rsplit('/').next().unwrap_or_default()
    }

    /// Git tag of the pristine upstream commit in `engine/`.
    pub fn base_tag(&self) -> String {
        format!("upstream-{}", self.version)
    }
}

fn is_hex(s: &str, len: usize, upper: bool) -> bool {
    s.len() == len
        && s.chars().all(|c| {
            c.is_ascii_digit()
                || if upper {
                    ('A'..='F').contains(&c)
                } else {
                    ('a'..='f').contains(&c)
                }
        })
}

/// The repository checkout `nb-tool` operates on.
pub struct Project {
    pub root: PathBuf,
    pub upstream: Upstream,
}

impl Project {
    /// Finds the repository root by walking up from `start` to the first
    /// directory that contains `upstream.json`.
    pub fn discover(start: &Path) -> Result<Self> {
        let Some(root) = start
            .ancestors()
            .find(|dir| dir.join(UPSTREAM_FILE).is_file())
        else {
            bail!(
                "no {UPSTREAM_FILE} found in {} or its parents: run nb-tool inside the repository",
                start.display()
            );
        };
        let path = root.join(UPSTREAM_FILE);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        Ok(Self {
            root: root.to_path_buf(),
            upstream: Upstream::parse(&text)?,
        })
    }

    /// Extracted (and patched) Firefox source tree.
    pub fn engine_dir(&self) -> PathBuf {
        self.root.join("engine")
    }

    /// Staging directory used while extracting, so `engine/` never holds a
    /// half-extracted tree.
    pub fn engine_staging_dir(&self) -> PathBuf {
        self.root.join("engine.tmp")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.root.join(".cache")
    }

    pub fn branding_dir(&self) -> PathBuf {
        self.root.join("branding")
    }

    /// Nebbia's default preferences.
    pub fn prefs_file(&self) -> PathBuf {
        self.root.join("prefs").join("nebbia.js")
    }

    pub fn patches_dir(&self) -> PathBuf {
        self.root.join("patches")
    }

    /// Objdir of a mozconfig, as set by its `MOZ_OBJDIR` line.
    pub fn objdir(&self, mozconfig: &str) -> Result<PathBuf> {
        self.mozconfig(mozconfig)?;
        Ok(self.engine_dir().join(format!("obj-nb-{mozconfig}")))
    }

    pub fn mozconfig(&self, name: &str) -> Result<PathBuf> {
        ensure!(
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
            "invalid mozconfig name {name:?}"
        );
        let path = self.root.join("mozconfigs").join(name);
        ensure!(path.is_file(), "mozconfig not found: {}", path.display());
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "6b87d451c34a5d9887ba8943fd422b41178c0ec8e7fe5e06e96a9d7689947967";
    const FPR: &str = "14F26682D0916CDD81E37B6D61B7B526D98F0353";

    fn json(url: &str, sha: &str) -> String {
        format!(
            r#"{{"product":"firefox","version":"161.0.1",
                "source":{{"url":"{url}","sha256":"{sha}"}},
                "release_key_fingerprint":"{FPR}"}}"#
        )
    }

    const URL: &str = "https://archive.mozilla.org/pub/firefox/releases/161.0.1/source/firefox-161.0.1.source.tar.xz";

    #[test]
    fn parses_valid_file() {
        let up = Upstream::parse(&json(URL, SHA)).unwrap();
        assert_eq!(up.tarball_name(), "firefox-161.0.1.source.tar.xz");
        assert_eq!(up.base_tag(), "upstream-161.0.1");
    }

    #[test]
    fn rejects_plain_http() {
        let url = URL.replace("https://", "http://");
        assert!(Upstream::parse(&json(&url, SHA)).is_err());
    }

    #[test]
    fn rejects_other_hosts() {
        let url = URL.replace("archive.mozilla.org", "archive.mozilla.org.evil.example");
        assert!(Upstream::parse(&json(&url, SHA)).is_err());
    }

    #[test]
    fn rejects_bad_hash() {
        assert!(Upstream::parse(&json(URL, &SHA.to_uppercase())).is_err());
        assert!(Upstream::parse(&json(URL, &SHA[1..])).is_err());
    }

    #[test]
    fn rejects_tarball_of_another_version() {
        let url = URL.replace("firefox-161.0.1.source", "firefox-160.0.source");
        assert!(Upstream::parse(&json(&url, SHA)).is_err());
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = json(URL, SHA).replacen('{', r#"{"extra":1,"#, 1);
        assert!(Upstream::parse(&text).is_err());
    }
}
