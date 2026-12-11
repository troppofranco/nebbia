// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Replacing an installation (the directory unpacked from a release
//! package) with a verified package.
//!
//! The package is unpacked next to the installation, checked, then swapped
//! in with two renames on the same file system; if the second fails the
//! first is undone. Only regular files and directories are unpacked, and
//! never outside the target (tar's `unpack_in`).

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use tar::{Archive, EntryType};

use crate::version::Version;

/// File in the installation that holds its Nebbia version.
pub const VERSION_FILE: &str = "nebbia-release";
/// Top directory of a package, and the browser binary inside it.
const PACKAGE_DIR: &str = "nebbia";
const BINARY: &str = "nebbia";

/// File the Arch package puts in the installation (packaging/arch). Its
/// absence means a tarball unpacked by the user.
pub const KIND_FILE: &str = "nebbia-package";

/// How the installation was made, so how it must be updated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The release tarball, unpacked by the user: replaced in place.
    Tarball,
    /// The Arch package, owned by pacman: updated with `pacman -U`.
    Arch,
}

pub fn kind(install: &Path) -> Result<Kind> {
    let path = install.join(KIND_FILE);
    match fs::read_to_string(&path) {
        Ok(text) if text.trim() == "arch" => Ok(Kind::Arch),
        Ok(text) => bail!("{}: unknown package kind {:?}", path.display(), text.trim()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kind::Tarball),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

pub fn installed_version(install: &Path) -> Result<Version> {
    let path = install.join(VERSION_FILE);
    fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?
        .parse()
}

/// Processes other than this one whose executable is inside `install`.
#[cfg(target_os = "linux")]
pub fn running_from(install: &Path) -> Result<Vec<u32>> {
    let install = install.canonicalize()?;
    let me = std::process::id();
    let mut pids = Vec::new();
    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if pid == me {
            continue;
        }
        // Other users' processes are unreadable: they cannot be running a
        // copy this user is allowed to replace anyway.
        if let Ok(exe) = fs::read_link(entry.path().join("exe"))
            && exe.starts_with(&install)
        {
            pids.push(pid);
        }
    }
    Ok(pids)
}

/// Waits until process `pid` has exited and no process runs from `install`
/// any more (content processes outlive the parent by a moment).
#[cfg(target_os = "linux")]
pub fn wait_until_closed(install: &Path, pid: u32, timeout: Duration) -> Result<()> {
    let start = std::time::Instant::now();
    let proc_dir = PathBuf::from(format!("/proc/{pid}"));
    while proc_dir.exists() || !running_from(install)?.is_empty() {
        ensure!(
            start.elapsed() < timeout,
            "Nebbia did not close within {} s: nothing installed",
            timeout.as_secs()
        );
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

/// Windows and macOS packages do not exist yet (docs/platforms.md).
#[cfg(not(target_os = "linux"))]
pub fn wait_until_closed(_install: &Path, _pid: u32, _timeout: Duration) -> Result<()> {
    bail!("--wait-pid is only supported on Linux for now")
}

/// Starts Nebbia from `install` with `profile`, detached from this process.
#[cfg(unix)]
pub fn start(install: &Path, profile: &Path) -> Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let binary = install.join(BINARY);
    Command::new(&binary)
        .arg("--profile")
        .arg(profile)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| format!("starting {}", binary.display()))?;
    Ok(())
}

#[cfg(not(unix))]
pub fn start(_install: &Path, _profile: &Path) -> Result<()> {
    bail!("restarting Nebbia is only supported on Unix for now")
}

fn sibling(install: &Path, suffix: &str) -> Result<PathBuf> {
    let name = install
        .file_name()
        .context("the installation path has no directory name")?
        .to_string_lossy();
    let parent = install.parent().context("the installation has no parent")?;
    Ok(parent.join(format!(".{name}.{suffix}-{}", std::process::id())))
}

/// Unpacks a .tar.xz package into `dest` and returns the path of its
/// `nebbia/` directory.
pub fn unpack(package: &[u8], dest: &Path) -> Result<PathBuf> {
    fs::create_dir(dest).with_context(|| format!("creating {}", dest.display()))?;
    let mut archive = Archive::new(liblzma::read::XzDecoder::new(Cursor::new(package)));
    archive.set_preserve_permissions(true);
    for entry in archive.entries().context("reading the package")? {
        let mut entry = entry.context("reading the package")?;
        let path = entry.path()?.into_owned();
        match entry.header().entry_type() {
            EntryType::Regular | EntryType::Directory => {}
            other => bail!("{}: {other:?} entries are not allowed", path.display()),
        }
        ensure!(
            path.starts_with(PACKAGE_DIR),
            "{}: outside the {PACKAGE_DIR}/ directory",
            path.display()
        );
        ensure!(
            entry.unpack_in(dest)?,
            "{}: path escapes the target",
            path.display()
        );
    }
    let root = dest.join(PACKAGE_DIR);
    ensure!(
        root.join(BINARY).is_file(),
        "the package has no {PACKAGE_DIR}/{BINARY}"
    );
    Ok(root)
}

/// Replaces `install` with the verified `package` of `version`.
pub fn replace(install: &Path, package: &[u8], version: &Version) -> Result<()> {
    let staging = sibling(install, "new")?;
    let old = sibling(install, "old")?;
    let result = (|| {
        let root = unpack(package, &staging)?;
        let packaged = installed_version(&root)?;
        ensure!(
            &packaged == version,
            "the package says it is {packaged}, the release says {version}"
        );
        fs::rename(install, &old).with_context(|| format!("moving {} aside", install.display()))?;
        if let Err(e) = fs::rename(&root, install) {
            fs::rename(&old, install).context("restoring the previous installation")?;
            return Err(e).context("moving the new version in place");
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    if result.is_ok() {
        let _ = fs::remove_dir_all(&old);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(files: &[(&str, &[u8])], extra: impl FnOnce(&mut tar::Builder<Vec<u8>>)) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (path, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder.append_data(&mut header, path, *data).unwrap();
        }
        extra(&mut builder);
        let tar = builder.into_inner().unwrap();
        let mut xz = Vec::new();
        let mut enc = liblzma::read::XzEncoder::new(Cursor::new(tar), 1);
        std::io::Read::read_to_end(&mut enc, &mut xz).unwrap();
        xz
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nb-updater-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_the_package_kind() {
        let dir = tmp("kind");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(kind(&dir).unwrap(), Kind::Tarball);
        fs::write(dir.join(KIND_FILE), "arch\n").unwrap();
        assert_eq!(kind(&dir).unwrap(), Kind::Arch);
        fs::write(dir.join(KIND_FILE), "deb\n").unwrap();
        assert!(kind(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn replaces_an_installation() {
        let base = tmp("replace");
        let install = base.join("nebbia");
        fs::create_dir(&install).unwrap();
        fs::write(install.join(VERSION_FILE), "161.0.1-1\n").unwrap();
        fs::write(install.join("old-file"), "x").unwrap();

        let v2: Version = "161.0.1-2".parse().unwrap();
        let pkg = package(
            &[
                ("nebbia/nebbia", b"bin"),
                ("nebbia/nebbia-release", b"161.0.1-2\n"),
            ],
            |_| {},
        );
        replace(&install, &pkg, &v2).unwrap();
        assert_eq!(installed_version(&install).unwrap(), v2);
        assert!(!install.join("old-file").exists());
        let leftovers: Vec<_> = fs::read_dir(&base).unwrap().collect();
        assert_eq!(leftovers.len(), 1);

        // A package whose version file disagrees with the release is refused
        // and the installation is left alone.
        let v3: Version = "161.0.1-3".parse().unwrap();
        assert!(replace(&install, &pkg, &v3).is_err());
        assert_eq!(installed_version(&install).unwrap(), v2);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn refuses_links_and_stray_paths() {
        let base = tmp("unpack");
        let link = package(&[("nebbia/nebbia", b"bin")], |b| {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(EntryType::Symlink);
            h.set_size(0);
            h.set_cksum();
            b.append_link(&mut h, "nebbia/evil", "/etc/passwd").unwrap();
        });
        assert!(unpack(&link, &base.join("a")).is_err());
        let stray = package(&[("nebbia/nebbia", b"bin"), ("other/x", b"x")], |_| {});
        assert!(unpack(&stray, &base.join("b")).is_err());
        let no_binary = package(&[("nebbia/readme", b"x")], |_| {});
        assert!(unpack(&no_binary, &base.join("c")).is_err());
        fs::remove_dir_all(&base).unwrap();
    }
}
