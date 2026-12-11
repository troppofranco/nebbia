// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The release package: the archive `mach package` makes, with the Nebbia
//! version file and the updater added, under the name the updater looks
//! for (docs/updates.md).
//!
//! The package is not signed here: the release key never sits on a build
//! machine's disk next to nb-tool, and signing stays a separate, explicit
//! step (minisign, with the trusted comment this prints).

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use tar::{Archive, Builder, EntryType, Header};

/// Top directory of the archive `mach package` makes (the app name).
const TOP: &str = "nebbia";
/// Files the release package adds; names shared with nebbia-updater.
const VERSION_FILE: &str = "nebbia-release";
const UPDATER: &str = "nebbia-updater";

pub struct Package {
    pub path: PathBuf,
    pub version: String,
}

impl Package {
    pub fn file_name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    }

    /// The trusted comment the signature must carry (nebbia-updater's
    /// `verify::trusted_comment`).
    pub fn trusted_comment(&self) -> String {
        format!("nebbia {} {}", self.version, self.file_name())
    }
}

/// Name of the archive `mach package` makes for `firefox_version`.
pub fn mach_package_name(firefox_version: &str) -> String {
    format!("{TOP}-{firefox_version}.en-US.linux-x86_64.tar.xz")
}

/// The Nebbia release number in a release tag (`v161.0.1-2` → 2), which
/// must be for `firefox_version`.
pub fn release_from_tag(tag: &str, firefox_version: &str) -> Result<u32> {
    let (firefox, release) = tag
        .strip_prefix('v')
        .and_then(|t| t.rsplit_once('-'))
        .with_context(|| format!("tag {tag:?} is not v<firefox version>-<release>"))?;
    ensure!(
        firefox == firefox_version,
        "tag {tag:?} is for Firefox {firefox}, upstream.json is at {firefox_version}"
    );
    ensure!(
        !release.is_empty() && release.chars().all(|c| c.is_ascii_digit()),
        "tag {tag:?}: {release:?} is not a release number"
    );
    Ok(release.parse()?)
}

pub fn release_package_name(version: &str) -> String {
    format!("{TOP}-{version}-linux-x86_64.tar.xz")
}

/// Copies `input` (from `mach package`) to `out_dir`, adding the version
/// file and the updater binary.
pub fn repack(input: &Path, updater: &Path, version: &str, out_dir: &Path) -> Result<Package> {
    let updater_bin =
        fs::read(updater).with_context(|| format!("reading {}", updater.display()))?;
    fs::create_dir_all(out_dir)?;
    let path = out_dir.join(release_package_name(version));
    let partial = path.with_extension("xz.partial");
    let result = (|| {
        let file = File::open(input).with_context(|| format!("opening {}", input.display()))?;
        let mut archive = Archive::new(liblzma::read::XzDecoder::new(BufReader::with_capacity(
            1 << 20,
            file,
        )));
        let out = BufWriter::new(File::create(&partial)?);
        let mut builder = Builder::new(liblzma::write::XzEncoder::new(out, 9));
        builder.mode(tar::HeaderMode::Complete);
        let mut has_binary = false;
        for entry in archive.entries().context("reading the package")? {
            let mut entry = entry.context("reading the package")?;
            let entry_path = entry.path()?.into_owned();
            match entry.header().entry_type() {
                EntryType::Regular | EntryType::Directory => {}
                other => bail!(
                    "{}: {other:?} entries are not allowed (nebbia-updater refuses them)",
                    entry_path.display()
                ),
            }
            ensure!(
                entry_path.starts_with(TOP),
                "{}: outside {TOP}/",
                entry_path.display()
            );
            let name = entry_path.strip_prefix(TOP)?;
            ensure!(
                name != Path::new(VERSION_FILE) && name != Path::new(UPDATER),
                "{} is already in the package",
                entry_path.display()
            );
            has_binary |= name == Path::new(TOP);
            // append_data writes the path again, with a GNU long-name entry
            // when it needs one; append would keep only the raw header and
            // truncate paths of 100 bytes or more.
            let mut header = entry.header().clone();
            builder.append_data(&mut header, &entry_path, &mut entry)?;
        }
        ensure!(has_binary, "the package has no {TOP}/{TOP}");
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        for (name, mode, data) in [
            (VERSION_FILE, 0o644, format!("{version}\n").into_bytes()),
            (UPDATER, 0o755, updater_bin),
        ] {
            let mut header = Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(mode);
            header.set_mtime(now);
            header.set_cksum();
            builder.append_data(&mut header, format!("{TOP}/{name}"), data.as_slice())?;
        }
        builder
            .into_inner()?
            .finish()?
            .into_inner()
            .map_err(|e| e.into_error())?
            .flush()?;
        fs::rename(&partial, &path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result?;
    Ok(Package {
        path,
        version: version.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn mach_package(dir: &Path, files: &[&str]) -> PathBuf {
        let mut builder = Builder::new(Vec::new());
        for path in files {
            let mut header = Header::new_gnu();
            header.set_size(1);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, path, &b"x"[..]).unwrap();
        }
        let tar = builder.into_inner().unwrap();
        let mut xz = Vec::new();
        liblzma::read::XzEncoder::new(tar.as_slice(), 1)
            .read_to_end(&mut xz)
            .unwrap();
        let path = dir.join(mach_package_name("161.0.1"));
        fs::write(&path, xz).unwrap();
        path
    }

    fn list(path: &Path) -> Vec<String> {
        let file = File::open(path).unwrap();
        let mut archive = Archive::new(liblzma::read::XzDecoder::new(file));
        archive
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().display().to_string())
            .collect()
    }

    #[test]
    fn adds_version_and_updater() {
        let dir = tempfile::tempdir().unwrap();
        let input = mach_package(dir.path(), &["nebbia/nebbia", "nebbia/libxul.so"]);
        let updater = dir.path().join("updater");
        fs::write(&updater, b"bin").unwrap();
        let pkg = repack(&input, &updater, "161.0.1-2", &dir.path().join("out")).unwrap();
        assert_eq!(pkg.file_name(), "nebbia-161.0.1-2-linux-x86_64.tar.xz");
        assert_eq!(
            pkg.trusted_comment(),
            "nebbia 161.0.1-2 nebbia-161.0.1-2-linux-x86_64.tar.xz"
        );
        assert_eq!(
            list(&pkg.path),
            [
                "nebbia/nebbia",
                "nebbia/libxul.so",
                "nebbia/nebbia-release",
                "nebbia/nebbia-updater"
            ]
        );
    }

    #[test]
    fn reads_release_tags() {
        assert_eq!(release_from_tag("v161.0.1-2", "161.0.1").unwrap(), 2);
        for bad in [
            "161.0.1-2",
            "v161.0.2-2",
            "v161.0.1",
            "v161.0.1-",
            "v161.0.1-2b",
        ] {
            assert!(release_from_tag(bad, "161.0.1").is_err(), "{bad}");
        }
    }

    #[test]
    fn refuses_unexpected_packages() {
        let dir = tempfile::tempdir().unwrap();
        let updater = dir.path().join("updater");
        fs::write(&updater, b"bin").unwrap();
        let out = dir.path().join("out");
        let no_binary = mach_package(dir.path(), &["nebbia/libxul.so"]);
        assert!(repack(&no_binary, &updater, "161.0.1-1", &out).is_err());
        let stray = mach_package(dir.path(), &["nebbia/nebbia", "other"]);
        assert!(repack(&stray, &updater, "161.0.1-1", &out).is_err());
        let dup = mach_package(dir.path(), &["nebbia/nebbia", "nebbia/nebbia-release"]);
        assert!(repack(&dup, &updater, "161.0.1-1", &out).is_err());
        assert!(fs::read_dir(&out).unwrap().next().is_none());
    }
}
