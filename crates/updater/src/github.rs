// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The latest release on GitHub and the two files Nebbia needs from it.
//!
//! Only HTTPS, only GitHub hosts (after redirects too), and bounded sizes.
//! None of this is what makes an update trustworthy: the minisign signature
//! is (`verify.rs`). These checks only keep the updater from talking to or
//! downloading anything unexpected.

use std::io::Read;

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use ureq::Agent;
use ureq::http::Uri;

use crate::version::Version;

/// Hosts the updater may contact: the API, release downloads and the
/// storage they redirect to.
const HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const MAX_JSON: u64 = 1024 * 1024;
const MAX_SIGNATURE: u64 = 16 * 1024;
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct ApiRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ApiAsset>,
}

#[derive(Debug, Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// File name of the package, also part of the signed trusted comment.
    pub package_name: String,
    pub package_url: String,
    pub signature_url: String,
}

/// File name of the Linux x86-64 package of `version`.
pub fn package_name(version: &Version) -> String {
    format!("nebbia-{version}-linux-x86_64.tar.xz")
}

/// The version in a package file name (the inverse of `package_name`).
pub fn version_of_package(name: &str) -> Result<Version> {
    let version: Version = name
        .strip_prefix("nebbia-")
        .and_then(|n| n.strip_suffix("-linux-x86_64.tar.xz"))
        .with_context(|| format!("{name:?} is not a Nebbia package name"))?
        .parse()?;
    ensure!(
        package_name(&version) == name,
        "{name:?} is not a Nebbia package name"
    );
    Ok(version)
}

/// Picks the package and its signature out of a `releases/latest` answer.
pub fn parse_release(json: &str) -> Result<Release> {
    let release: ApiRelease = serde_json::from_str(json).context("parsing the release")?;
    ensure!(
        !release.draft && !release.prerelease,
        "the latest release is a draft or a pre-release"
    );
    let version = Version::from_tag(&release.tag_name)?;
    let package_name = package_name(&version);
    let signature_name = format!("{package_name}.minisig");
    let url_of = |name: &str| {
        release
            .assets
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.browser_download_url.clone())
            .with_context(|| format!("release {} has no {name}", release.tag_name))
    };
    Ok(Release {
        package_url: url_of(&package_name)?,
        signature_url: url_of(&signature_name)?,
        version,
        package_name,
    })
}

/// `owner/name`, each part made of letters, digits, `-`, `_` and `.`, and
/// not starting with a dot.
fn valid_repo(repo: &str) -> bool {
    let parts: Vec<&str> = repo.split('/').collect();
    parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
}

fn check_url(url: &str) -> Result<()> {
    let uri: Uri = url.parse().with_context(|| format!("bad URL {url}"))?;
    ensure!(
        uri.scheme_str() == Some("https"),
        "refusing {url}: not HTTPS"
    );
    let host = uri.host().unwrap_or_default();
    ensure!(
        HOSTS.contains(&host),
        "refusing {url}: {host} is not a GitHub host"
    );
    Ok(())
}

pub struct Client {
    agent: Agent,
}

impl Client {
    pub fn new() -> Self {
        let config = Agent::config_builder()
            .https_only(true)
            .user_agent(concat!("nebbia-updater/", env!("CARGO_PKG_VERSION")))
            .build();
        Self {
            agent: config.into(),
        }
    }

    fn get(&self, url: &str, limit: u64, accept: &str) -> Result<Vec<u8>> {
        check_url(url)?;
        let mut response = self
            .agent
            .get(url)
            .header("Accept", accept)
            .call()
            .with_context(|| format!("downloading {url}"))?;
        if let Some(final_uri) = response.extensions().get::<Uri>() {
            check_url(&final_uri.to_string())?;
        }
        let mut data = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limit + 1)
            .read_to_end(&mut data)
            .with_context(|| format!("reading {url}"))?;
        if data.len() as u64 > limit {
            bail!("{url} is larger than {limit} bytes");
        }
        Ok(data)
    }

    pub fn latest(&self, repo: &str) -> Result<Release> {
        ensure!(valid_repo(repo), "bad repository name {repo:?}");
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let json = self.get(&url, MAX_JSON, "application/vnd.github+json")?;
        parse_release(std::str::from_utf8(&json).context("release is not UTF-8")?)
    }

    pub fn signature(&self, release: &Release) -> Result<String> {
        let data = self.get(
            &release.signature_url,
            MAX_SIGNATURE,
            "application/octet-stream",
        )?;
        String::from_utf8(data).context("signature is not UTF-8")
    }

    pub fn package(&self, release: &Release) -> Result<Vec<u8>> {
        self.get(
            &release.package_url,
            MAX_PACKAGE,
            "application/octet-stream",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{
        "tag_name": "v161.0.1-2", "draft": false, "prerelease": false,
        "assets": [
            {"name": "nebbia-161.0.1-2-linux-x86_64.tar.xz",
             "browser_download_url": "https://github.com/o/r/releases/download/v161.0.1-2/nebbia-161.0.1-2-linux-x86_64.tar.xz"},
            {"name": "nebbia-161.0.1-2-linux-x86_64.tar.xz.minisig",
             "browser_download_url": "https://github.com/o/r/releases/download/v161.0.1-2/nebbia-161.0.1-2-linux-x86_64.tar.xz.minisig"}
        ]}"#;

    #[test]
    fn picks_package_and_signature() {
        let r = parse_release(JSON).unwrap();
        assert_eq!(r.version.to_string(), "161.0.1-2");
        assert_eq!(r.package_name, "nebbia-161.0.1-2-linux-x86_64.tar.xz");
        assert!(r.signature_url.ends_with(".minisig"));
    }

    #[test]
    fn rejects_prereleases_and_missing_files() {
        assert!(
            parse_release(&JSON.replace(r#""prerelease": false"#, r#""prerelease": true"#))
                .is_err()
        );
        assert!(parse_release(&JSON.replace(".minisig\"", ".sig\"")).is_err());
        assert!(parse_release(&JSON.replace("v161.0.1-2\"", "nightly\"")).is_err());
    }

    #[test]
    fn reads_package_names() {
        let v = version_of_package("nebbia-161.0.1-2-linux-x86_64.tar.xz").unwrap();
        assert_eq!(v.to_string(), "161.0.1-2");
        assert!(version_of_package("nebbia-161.0.1-2-linux-x86_64.tar.gz").is_err());
        assert!(version_of_package("nebbia-161.00.1-2-linux-x86_64.tar.xz").is_err());
    }

    #[test]
    fn validates_repository_names() {
        assert!(valid_repo("troppofranco/nebbia"));
        assert!(valid_repo("a-b/c_d.e"));
        for bad in ["nebbia", "a/b/c", "../x", "a/..", "a/", "a/b?x", "a/b#"] {
            assert!(!valid_repo(bad), "{bad}");
        }
    }

    #[test]
    fn only_https_github() {
        assert!(check_url("https://github.com/o/r").is_ok());
        assert!(check_url("https://release-assets.githubusercontent.com/x").is_ok());
        assert!(check_url("http://github.com/o/r").is_err());
        assert!(check_url("https://github.com.evil.example/o").is_err());
        assert!(check_url("https://example.org/x").is_err());
    }
}
