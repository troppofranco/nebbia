// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Moving to a new Firefox release (docs/rebase.md).
//!
//! The new tarball's SHA-256 comes from Mozilla's `SHA256SUMS`, whose
//! OpenPGP signature is checked with `gpg` in a throwaway home directory:
//! the signing key must have the primary fingerprint pinned in
//! upstream.json. The `KEY` file is downloaded next to the sums, so the
//! pinned fingerprint, not the download, is what makes it trusted.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::download;
use crate::project::{Project, SOURCE_HOSTS};

const RELEASES: &str = "https://archive.mozilla.org/pub/firefox/releases";
const PRODUCT_DETAILS: &str = "https://product-details.mozilla.org/1.0/firefox_versions.json";
const PRODUCT_DETAILS_HOSTS: &[&str] = &["product-details.mozilla.org"];
/// Where docs/building.md keeps the record of verified releases.
const REGISTRY_HEADER: &str = "| Versione | Data | Firma | Sottochiave |";

/// What `rebase` found.
pub enum Outcome {
    UpToDate,
    /// `--version` was the current release: its pinned hash was checked
    /// against the signed sums again.
    Verified,
    /// `--check`: a newer release exists.
    Available(String),
    /// upstream.json now points at this release.
    Updated(String),
}

/// A stable release number: two to four dot-separated numbers.
fn parse_version(v: &str) -> Result<Vec<u64>> {
    let parts = v
        .split('.')
        .map(|p| {
            ensure!(
                !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()),
                "{v:?} is not a stable Firefox version"
            );
            Ok(p.parse()?)
        })
        .collect::<Result<Vec<u64>>>()?;
    ensure!(
        (2..=4).contains(&parts.len()),
        "{v:?} is not a stable Firefox version"
    );
    Ok(parts)
}

pub fn compare(a: &str, b: &str) -> Result<Ordering> {
    let (a, b) = (parse_version(a)?, parse_version(b)?);
    let len = a.len().max(b.len());
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    Ok((0..len)
        .map(|i| at(&a, i).cmp(&at(&b, i)))
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal))
}

pub fn parse_latest(json: &str) -> Result<String> {
    let value: serde_json::Value = serde_json::from_str(json).context("parsing product details")?;
    let latest = value["LATEST_FIREFOX_VERSION"]
        .as_str()
        .context("product details have no LATEST_FIREFOX_VERSION")?;
    parse_version(latest)?;
    Ok(latest.to_owned())
}

/// The SHA-256 of the source tarball of `version` in a `SHA256SUMS` file.
pub fn source_sha256(sums: &str, version: &str) -> Result<String> {
    let wanted = format!("source/firefox-{version}.source.tar.xz");
    let mut found = sums.lines().filter_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        (name.trim_start() == wanted).then(|| hash.to_owned())
    });
    let hash = found
        .next()
        .with_context(|| format!("SHA256SUMS has no {wanted}"))?;
    ensure!(found.next().is_none(), "SHA256SUMS lists {wanted} twice");
    ensure!(
        hash.len() == 64 && hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
        "bad SHA-256 for {wanted}"
    );
    Ok(hash)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Signature {
    /// Signature creation date (YYYY-MM-DD).
    pub date: String,
    /// Fingerprint of the (sub)key that made the signature.
    pub signing_key: String,
}

/// Reads `gpg --status-fd` output: exactly one good, valid signature whose
/// primary key is `pinned`, and nothing expired, revoked or bad.
pub fn parse_status(status: &str, pinned: &str) -> Result<Signature> {
    let mut good = 0;
    let mut valid = Vec::new();
    for line in status.lines() {
        let Some(rest) = line.strip_prefix("[GNUPG:] ") else {
            continue;
        };
        let fields: Vec<&str> = rest.split(' ').collect();
        match fields[0] {
            "GOODSIG" => good += 1,
            "VALIDSIG" => valid.push(fields[1..].to_vec()),
            "BADSIG" | "ERRSIG" | "EXPSIG" | "EXPKEYSIG" | "REVKEYSIG" | "KEYREVOKED"
            | "NO_PUBKEY" => bail!("gpg: {rest}"),
            _ => {}
        }
    }
    ensure!(
        good == 1 && valid.len() == 1,
        "expected one good signature, gpg reported {good} good and {} valid",
        valid.len()
    );
    let v = &valid[0];
    ensure!(v.len() >= 10, "unexpected VALIDSIG line from gpg");
    ensure!(
        v[9] == pinned,
        "SHA256SUMS is signed by primary key {}, not the pinned {pinned}",
        v[9]
    );
    Ok(Signature {
        date: v[1].to_owned(),
        signing_key: v[0].to_owned(),
    })
}

/// Verifies `SHA256SUMS.asc` over `SHA256SUMS` in `dir` with the `KEY` file
/// there, in a fresh gpg home that is removed afterwards.
fn verify_sums(dir: &Path, pinned: &str) -> Result<Signature> {
    let home = dir.join("gnupg");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir(&home)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?;
    }
    let gpg = |args: &[&str]| -> Result<std::process::Output> {
        Command::new("gpg")
            .env_remove("GNUPGHOME")
            .args(["--batch", "--no-tty", "--homedir"])
            .arg(&home)
            .args(args)
            .current_dir(dir)
            .output()
            .context("running gpg (is GnuPG installed?)")
    };
    let result = (|| {
        let import = gpg(&["--import", "KEY"])?;
        ensure!(
            import.status.success(),
            "gpg --import KEY failed: {}",
            String::from_utf8_lossy(&import.stderr)
        );
        let out = gpg(&[
            "--status-fd",
            "1",
            "--verify",
            "SHA256SUMS.asc",
            "SHA256SUMS",
        ])?;
        let sig = parse_status(&String::from_utf8_lossy(&out.stdout), pinned)?;
        ensure!(out.status.success(), "gpg --verify failed");
        Ok(sig)
    })();
    let _ = Command::new("gpgconf")
        .arg("--homedir")
        .arg(&home)
        .args(["--kill", "all"])
        .output();
    let _ = fs::remove_dir_all(&home);
    result
}

fn latest_version(cache: &Path) -> Result<String> {
    let path = cache.join("firefox_versions.json");
    download::download(PRODUCT_DETAILS, PRODUCT_DETAILS_HOSTS, &path)?;
    parse_latest(&fs::read_to_string(&path)?)
}

/// Downloads and verifies the sums of `version`; returns the tarball hash
/// and the signature.
fn verified_hash(project: &Project, version: &str) -> Result<(String, Signature)> {
    let dir = project.cache_dir().join(format!("firefox-{version}-sums"));
    fs::create_dir_all(&dir)?;
    for name in ["SHA256SUMS", "SHA256SUMS.asc", "KEY"] {
        let url = format!("{RELEASES}/{version}/{name}");
        download::download(&url, SOURCE_HOSTS, &dir.join(name))?;
    }
    let signature = verify_sums(&dir, &project.upstream.release_key_fingerprint)?;
    let sums = fs::read_to_string(dir.join("SHA256SUMS"))?;
    let hash = source_sha256(&sums, version)?;
    Ok((hash, signature))
}

fn write_upstream(project: &Project, version: &str, sha256: &str) -> Result<PathBuf> {
    let up = &project.upstream;
    let json = serde_json::json!({
        "product": up.product,
        "version": version,
        "source": {
            "url": format!("{RELEASES}/{version}/source/firefox-{version}.source.tar.xz"),
            "sha256": sha256,
        },
        "release_key_fingerprint": up.release_key_fingerprint,
    });
    let path = project.root.join(crate::project::UPSTREAM_FILE);
    fs::write(&path, serde_json::to_string_pretty(&json)? + "\n")?;
    // Re-read through the validating parser.
    Project::discover(&project.root)?;
    Ok(path)
}

fn spaced(fpr: &str) -> String {
    fpr.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Adds a row for `version` to the registry table of docs/building.md.
pub fn add_registry_row(doc: &str, version: &str, sig: &Signature, pinned: &str) -> Result<String> {
    let start = doc
        .find(REGISTRY_HEADER)
        .context("docs/building.md has no registry table")?;
    let mut end = start;
    for line in doc[start..].split_inclusive('\n') {
        if !line.starts_with('|') {
            break;
        }
        end += line.len();
    }
    let row = format!(
        "| {version} | {} | GOODSIG, primaria `{}…{}` | `{}` |\n",
        sig.date,
        &pinned[..4],
        &pinned[pinned.len() - 4..],
        spaced(&sig.signing_key)
    );
    let mut out = doc.to_owned();
    if !doc[..end].ends_with('\n') {
        out.insert(end, '\n');
        end += 1;
    }
    out.insert_str(end, &row);
    Ok(out)
}

pub fn run(project: &Project, version: Option<String>, check: bool) -> Result<Outcome> {
    let current = &project.upstream.version;
    fs::create_dir_all(project.cache_dir())?;
    let target = match version {
        Some(v) => {
            parse_version(&v)?;
            v
        }
        None => latest_version(&project.cache_dir())?,
    };
    match compare(&target, current)? {
        Ordering::Less => bail!("{target} is older than the current {current}"),
        Ordering::Equal => {
            if check {
                return Ok(Outcome::UpToDate);
            }
            // Same version: re-verify the pinned hash.
            let (hash, sig) = verified_hash(project, &target)?;
            ensure!(
                hash == project.upstream.source.sha256,
                "the signed SHA256SUMS says {hash}, upstream.json says {}",
                project.upstream.source.sha256
            );
            eprintln!(
                "Firefox {target}: the pinned SHA-256 matches the signed SHA256SUMS ({}, key {}).",
                sig.date, sig.signing_key
            );
            return Ok(Outcome::Verified);
        }
        Ordering::Greater if check => return Ok(Outcome::Available(target)),
        Ordering::Greater => {}
    }
    let (hash, sig) = verified_hash(project, &target)?;
    eprintln!(
        "SHA256SUMS of {target}: good signature from {} on {}.",
        sig.signing_key, sig.date
    );
    write_upstream(project, &target, &hash)?;
    let doc_path = project.root.join("docs/building.md");
    let doc = fs::read_to_string(&doc_path)?;
    fs::write(
        &doc_path,
        add_registry_row(
            &doc,
            &target,
            &sig,
            &project.upstream.release_key_fingerprint,
        )?,
    )?;
    Ok(Outcome::Updated(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PINNED: &str = "14F26682D0916CDD81E37B6D61B7B526D98F0353";
    const SUBKEY: &str = "827E658608679618CD349F93678E455D76767AA3";

    #[test]
    fn compares_versions() {
        assert_eq!(compare("161.0.1", "161.0").unwrap(), Ordering::Greater);
        assert_eq!(compare("161.0", "161.0.0").unwrap(), Ordering::Equal);
        assert_eq!(compare("99.0", "161.0").unwrap(), Ordering::Less);
        assert!(compare("162.0b3", "161.0").is_err());
        assert!(parse_latest(r#"{"LATEST_FIREFOX_VERSION": "162.0"}"#).is_ok());
        assert!(parse_latest(r#"{"LATEST_FIREFOX_VERSION": "162.0esr"}"#).is_err());
    }

    #[test]
    fn finds_the_source_hash() {
        let h = "a".repeat(64);
        let sums = format!(
            "{b}  linux-x86_64/en-US/firefox-162.0.tar.xz\n{h}  source/firefox-162.0.source.tar.xz\n",
            b = "b".repeat(64)
        );
        assert_eq!(source_sha256(&sums, "162.0").unwrap(), h);
        assert!(source_sha256(&sums, "162.0.1").is_err());
        assert!(source_sha256(&format!("{sums}{sums}"), "162.0").is_err());
    }

    fn validsig(primary: &str) -> String {
        format!(
            "[GNUPG:] NEWSIG\n[GNUPG:] GOODSIG 678E455D76767AA3 Mozilla Software Releases\n\
             [GNUPG:] VALIDSIG {SUBKEY} 2026-12-07 1796600000 0 4 0 1 10 00 {primary}\n"
        )
    }

    #[test]
    fn checks_gpg_status() {
        let sig = parse_status(&validsig(PINNED), PINNED).unwrap();
        assert_eq!(sig.date, "2026-12-07");
        assert_eq!(sig.signing_key, SUBKEY);
        assert!(parse_status(&validsig(SUBKEY), PINNED).is_err());
        assert!(parse_status("[GNUPG:] BADSIG x y", PINNED).is_err());
        assert!(
            parse_status(
                &format!("{}[GNUPG:] EXPKEYSIG x\n", validsig(PINNED)),
                PINNED
            )
            .is_err()
        );
        assert!(parse_status("", PINNED).is_err());
    }

    #[test]
    fn appends_registry_rows() {
        let doc = format!(
            "Registro:\n\n{REGISTRY_HEADER}\n|---|---|---|---|\n| 161.0.1 | x | y | z |\n\nAfter.\n"
        );
        let sig = Signature {
            date: "2026-12-20".into(),
            signing_key: SUBKEY.into(),
        };
        let out = add_registry_row(&doc, "162.0", &sig, PINNED).unwrap();
        assert!(out.contains(
            "| 161.0.1 | x | y | z |\n| 162.0 | 2026-12-20 | GOODSIG, primaria `14F2…0353` | `827E 6586 0867 9618 CD34 9F93 678E 455D 7676 7AA3` |\n\nAfter."
        ));
    }
}
