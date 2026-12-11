// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Updating an installation made from the Arch package (`/opt/nebbia`,
//! owned by root and by pacman's database).
//!
//! The verified package is saved in a directory only this user can read,
//! then installed with `pkexec pacman -U`: polkit asks for the password in
//! its own window (an authentication agent must run in the session), and
//! pacman updates its database as with any other package. Nothing here
//! runs as root except pacman.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::log::say;

const PKEXEC: &str = "/usr/bin/pkexec";
const PACMAN: &str = "/usr/bin/pacman";

/// `$XDG_CACHE_HOME/nebbia-updater`, or `~/.cache/nebbia-updater`.
fn cache_dir() -> Result<PathBuf> {
    let base = match std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join(".cache"),
    };
    Ok(base.join("nebbia-updater"))
}

/// Saves the verified package as `name` in a directory private to this
/// user, replacing any earlier copy, and returns its path.
pub fn save(package: &[u8], name: &str) -> Result<PathBuf> {
    save_in(&cache_dir()?, package, name)
}

fn save_in(dir: &Path, package: &[u8], name: &str) -> Result<PathBuf> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .with_context(|| format!("creating {}", dir.display()))?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let path = dir.join(name);
    match fs::remove_file(&path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(e).with_context(|| format!("removing {}", path.display()));
        }
        _ => {}
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("creating {}", path.display()))?;
    file.write_all(package)?;
    file.sync_all()?;
    Ok(path)
}

/// Whether this system can install the package: pkexec and pacman exist.
pub fn available() -> bool {
    Path::new(PKEXEC).is_file() && Path::new(PACMAN).is_file()
}

/// Installs `package` with `pkexec pacman -U --noconfirm`.
///
/// The output is collected here, not inherited: when Nebbia started the
/// updater and quit, the pipes it gave it are closed, and pacman must not
/// be killed by SIGPIPE in the middle of a transaction.
pub fn install(package: &Path) -> Result<()> {
    if !available() {
        bail!("{PKEXEC} or {PACMAN} is missing: install the package by hand with pacman -U");
    }
    say!(
        "Installing {} with pacman (polkit asks for the password).",
        package.display()
    );
    let output = Command::new(PKEXEC)
        .arg(PACMAN)
        .args(["-U", "--noconfirm"])
        .arg(package)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("starting {PKEXEC}"))?;
    for line in String::from_utf8_lossy(&output.stdout)
        .lines()
        .chain(String::from_utf8_lossy(&output.stderr).lines())
    {
        say!("  {line}");
    }
    match output.status.code() {
        Some(0) => Ok(()),
        // pkexec(1): 126 when the authentication dialog was dismissed or
        // failed, 127 when not authorized or when no agent could ask.
        Some(126) => bail!("the password request was cancelled or failed: nothing installed"),
        Some(127) => bail!(
            "polkit refused, or no authentication agent is running in this session \
             (docs/packaging.md): nothing installed"
        ),
        Some(code) => bail!("pacman failed (exit code {code})"),
        None => bail!("pacman was killed by a signal"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_privately_and_replaces() {
        let home = std::env::temp_dir().join(format!("nb-pacman-{}", std::process::id()));
        let dir = home.join("nebbia-updater");
        let path = save_in(&dir, b"one", "p.pkg.tar.zst").unwrap();
        let path2 = save_in(&dir, b"two", "p.pkg.tar.zst").unwrap();
        assert_eq!(path, path2);
        assert_eq!(fs::read(&path).unwrap(), b"two");
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        assert_eq!(mode(&path), 0o600);
        fs::remove_dir_all(&home).unwrap();
    }
}
