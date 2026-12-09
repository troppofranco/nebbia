// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Extensions shipped with Nebbia, pinned in `addons.json`.
//!
//! Each one is the XPI signed by addons.mozilla.org, downloaded once into
//! `.cache/addons/` and checked against its pinned SHA-256. The build puts
//! it in `distribution/extensions/`, from where Gecko installs it into new
//! profiles: the signature is still verified, the user can remove it, and
//! a removed extension is not installed again
//! (`XPIInstall.installDistributionAddon`).

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::download;
use crate::project::Project;

pub const ADDONS_FILE: &str = "addons.json";
/// Extensions are downloaded only from AMO, which signs them.
pub const ADDON_HOSTS: &[&str] = &["addons.mozilla.org"];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddonsFile {
    addons: Vec<Addon>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Addon {
    /// Gecko add-on ID; the XPI must be named after it.
    pub id: String,
    pub name: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    /// SPDX licence of the extension (distribution obligations).
    pub license: String,
    /// Where the corresponding source code is published.
    pub source: String,
}

impl Addon {
    /// File name Gecko expects in `distribution/extensions/`.
    pub fn file_name(&self) -> String {
        format!("{}.xpi", self.id)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_empty()
                && self
                    .id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "@._-{}".contains(c)),
            "invalid add-on ID {:?}",
            self.id
        );
        ensure!(
            !self.version.is_empty()
                && self
                    .version
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)),
            "{}: invalid version {:?}",
            self.id,
            self.version
        );
        ensure!(
            self.sha256.len() == 64
                && self
                    .sha256
                    .chars()
                    .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "{}: sha256 must be 64 lowercase hex digits",
            self.id
        );
        download::check_url(&self.url, ADDON_HOSTS).with_context(|| self.id.clone())?;
        ensure!(!self.license.is_empty(), "{}: license is missing", self.id);
        ensure!(
            self.source.starts_with("https://"),
            "{}: source must be an https URL",
            self.id
        );
        Ok(())
    }
}

pub fn parse(text: &str) -> Result<Vec<Addon>> {
    let file: AddonsFile = serde_json::from_str(text).context("parsing addons.json")?;
    let mut ids = HashSet::new();
    for addon in &file.addons {
        addon.validate()?;
        ensure!(ids.insert(&addon.id), "duplicate add-on {}", addon.id);
    }
    Ok(file.addons)
}

pub fn load(project: &Project) -> Result<Vec<Addon>> {
    let path = project.root.join(ADDONS_FILE);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    parse(&text)
}

/// Downloads (or reuses) every pinned XPI and returns its file name in
/// `distribution/extensions/` with its verified path in the cache.
pub fn fetch_all(project: &Project) -> Result<Vec<(String, PathBuf)>> {
    let dir = project.cache_dir().join("addons");
    fs::create_dir_all(&dir)?;
    let mut out = Vec::new();
    for addon in load(project)? {
        let path = dir.join(format!("{}-{}.xpi", addon.id, addon.version));
        download::fetch_verified(&addon.url, ADDON_HOSTS, &addon.sha256, &path)
            .with_context(|| format!("fetching {} {}", addon.name, addon.version))?;
        out.push((addon.file_name(), path));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"addons":[{"id":"uBlock0@raymondhill.net","name":"uBlock Origin","version":"1.77.4","url":"https://addons.mozilla.org/firefox/downloads/file/1/x.xpi","sha256":"5ffd52b863d5a02a639423e90252f7a7f8866c5599e360970f4d1f69dfc4b74a","license":"GPL-3.0-only","source":"https://github.com/gorhill/uBlock"}]}"#;

    #[test]
    fn parses_and_names_files() {
        let addons = parse(GOOD).unwrap();
        assert_eq!(addons[0].file_name(), "uBlock0@raymondhill.net.xpi");
    }

    #[test]
    fn rejects_bad_entries() {
        let other_host = GOOD.replace("addons.mozilla.org", "example.com");
        assert!(parse(&other_host).is_err());
        let bad_id = GOOD.replace("uBlock0@raymondhill.net", "../evil");
        assert!(parse(&bad_id).is_err());
        let short_hash = GOOD.replace("5ffd52b8", "");
        assert!(parse(&short_hash).is_err());
        let unknown_field = GOOD.replace("\"name\"", "\"extra\":1,\"name\"");
        assert!(parse(&unknown_field).is_err());
        let dup = GOOD.replace("}]}", &format!("}},{}]}}", &GOOD[11..GOOD.len() - 2]));
        assert!(parse(&dup).is_err());
    }
}
