// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The latest release on GitHub and the files Nebbia needs from it: the
//! tarball and, for installations from the Arch package, that package, each
//! with its minisign signature.
//!
//! Only HTTPS, only GitHub hosts (after redirects too), and bounded sizes.
//! None of this is what makes an update trustworthy: the minisign signature
//! is (`verify.rs`). These checks only keep the updater from talking to or
//! downloading anything unexpected.

use std::io::Read;
use std::time::Duration;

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
/// GitHub sends release downloads through one or two redirects.
const MAX_REDIRECTS: usize = 5;
/// A connection that stalls must not hang the updater: Nebbia waits for
/// `check`, and `update` restarts the browser only after the download.
const TIMEOUT_CONNECT: Duration = Duration::from_secs(30);
const TIMEOUT_RESPONSE: Duration = Duration::from_secs(60);
const TIMEOUT_READ: Duration = Duration::from_secs(60);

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

/// A package of a release and its signature.
#[derive(Debug, PartialEq, Eq)]
pub struct Asset {
    /// File name, also part of the signed trusted comment.
    pub name: String,
    pub url: String,
    pub signature_url: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub tarball: Asset,
    /// The Arch package, if the release has it with a signature (releases
    /// before 162.0-5 do not).
    pub arch: Option<Asset>,
}

/// File name of the Linux x86-64 package of `version`.
pub fn package_name(version: &Version) -> String {
    format!("nebbia-{version}-linux-x86_64.tar.xz")
}

/// File name of the Arch Linux package of `version` (packaging/arch).
pub fn arch_package_name(version: &Version) -> String {
    format!("nebbia-bin-{version}-x86_64.pkg.tar.zst")
}

/// The version in a package file name, tarball or Arch package (the
/// inverse of `package_name` and `arch_package_name`).
pub fn version_of_package(name: &str) -> Result<Version> {
    let (version, make): (_, fn(&Version) -> String) =
        if let Some(rest) = name.strip_prefix("nebbia-bin-") {
            (rest.strip_suffix("-x86_64.pkg.tar.zst"), arch_package_name)
        } else {
            (
                name.strip_prefix("nebbia-")
                    .and_then(|n| n.strip_suffix("-linux-x86_64.tar.xz")),
                package_name,
            )
        };
    let version: Version = version
        .with_context(|| format!("{name:?} is not a Nebbia package name"))?
        .parse()?;
    ensure!(
        make(&version) == name,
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
    let url_of = |name: &str| {
        release
            .assets
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.browser_download_url.clone())
    };
    let asset = |name: String| {
        Some(Asset {
            url: url_of(&name)?,
            signature_url: url_of(&format!("{name}.minisig"))?,
            name,
        })
    };
    let tarball = package_name(&version);
    Ok(Release {
        tarball: asset(tarball.clone())
            .with_context(|| format!("release {} has no signed {tarball}", release.tag_name))?,
        arch: asset(arch_package_name(&version)),
        version,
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

/// The absolute URL a redirect points to. Only absolute HTTPS URLs and
/// absolute paths on the same host are accepted.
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

pub struct Client {
    agent: Agent,
}

impl Client {
    pub fn new() -> Self {
        // Redirects are followed by hand (`get`), so that every hop is
        // checked against HOSTS, not only the first URL.
        let config = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_connect(Some(TIMEOUT_CONNECT))
            .timeout_recv_response(Some(TIMEOUT_RESPONSE))
            .timeout_per_read(Some(TIMEOUT_READ))
            .user_agent(concat!("nebbia-updater/", env!("CARGO_PKG_VERSION")))
            .build();
        Self {
            agent: config.into(),
        }
    }

    fn get(&self, url: &str, limit: u64, accept: &str) -> Result<Vec<u8>> {
        let mut current = url.to_owned();
        for _ in 0..=MAX_REDIRECTS {
            check_url(&current)?;
            let mut response = self
                .agent
                .get(&current)
                .header("Accept", accept)
                .call()
                .with_context(|| format!("downloading {current}"))?;
            if response.status().is_redirection() {
                let location = response
                    .headers()
                    .get("location")
                    .context("redirect without a Location header")?
                    .to_str()
                    .context("non-ASCII Location header")?;
                current = resolve_location(&current, location)?;
                continue;
            }
            ensure!(
                response.status().is_success(),
                "downloading {current}: HTTP {}",
                response.status()
            );
            let mut data = Vec::new();
            response
                .body_mut()
                .as_reader()
                .take(limit + 1)
                .read_to_end(&mut data)
                .with_context(|| format!("reading {current}"))?;
            if data.len() as u64 > limit {
                bail!("{url} is larger than {limit} bytes");
            }
            return Ok(data);
        }
        bail!("too many redirects for {url}")
    }

    pub fn latest(&self, repo: &str) -> Result<Release> {
        ensure!(valid_repo(repo), "bad repository name {repo:?}");
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let json = self.get(&url, MAX_JSON, "application/vnd.github+json")?;
        parse_release(std::str::from_utf8(&json).context("release is not UTF-8")?)
    }

    pub fn signature(&self, asset: &Asset) -> Result<String> {
        let data = self.get(
            &asset.signature_url,
            MAX_SIGNATURE,
            "application/octet-stream",
        )?;
        String::from_utf8(data).context("signature is not UTF-8")
    }

    pub fn package(&self, asset: &Asset) -> Result<Vec<u8>> {
        self.get(&asset.url, MAX_PACKAGE, "application/octet-stream")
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
        assert_eq!(r.tarball.name, "nebbia-161.0.1-2-linux-x86_64.tar.xz");
        assert!(r.tarball.signature_url.ends_with(".tar.xz.minisig"));
        assert_eq!(r.arch, None);
    }

    #[test]
    fn picks_the_signed_arch_package() {
        let pkg = "nebbia-bin-161.0.1-2-x86_64.pkg.tar.zst";
        let with = |names: &[&str]| {
            let extra: String = names
                .iter()
                .map(|n| format!(r#",{{"name": "{n}", "browser_download_url": "https://github.com/o/r/releases/download/v161.0.1-2/{n}"}}"#))
                .collect();
            parse_release(&JSON.replace("\n        ]}", &format!("{extra}]}}"))).unwrap()
        };
        let r = with(&[pkg, &format!("{pkg}.minisig")]);
        let arch = r.arch.unwrap();
        assert_eq!(arch.name, pkg);
        assert!(arch.url.ends_with(".pkg.tar.zst"));
        assert!(arch.signature_url.ends_with(".pkg.tar.zst.minisig"));
        // Without its signature the package is not offered.
        assert_eq!(with(&[pkg]).arch, None);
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
        let v = version_of_package("nebbia-bin-161.0.1-2-x86_64.pkg.tar.zst").unwrap();
        assert_eq!(v.to_string(), "161.0.1-2");
        assert!(version_of_package("nebbia-bin-161.0.1-2-x86_64.pkg.tar.xz").is_err());
        assert!(version_of_package("nebbia-bin-161.0.1-2-linux-x86_64.tar.xz").is_err());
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
    fn resolves_redirects() {
        assert_eq!(
            resolve_location(
                "https://github.com/a",
                "https://objects.githubusercontent.com/x"
            )
            .unwrap(),
            "https://objects.githubusercontent.com/x"
        );
        assert_eq!(
            resolve_location("https://github.com/a/b", "/c").unwrap(),
            "https://github.com/c"
        );
        assert!(resolve_location("https://github.com/a", "//evil.example/x").is_err());
        assert!(resolve_location("https://github.com/a", "http://github.com/x").is_err());
        assert!(resolve_location("https://github.com/a", "x").is_err());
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
