// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `nebbia-updater`: updates a Nebbia installation from GitHub Releases.
//!
//! Ships inside the installation, next to the `nebbia` binary. Order of
//! operations for `update`: read the installed version, ask GitHub for the
//! latest release, stop unless it is newer, download the package and its
//! .minisig, verify the signature and its trusted comment with the built-in
//! key, refuse if Nebbia is running, then unpack and swap. Nothing is
//! written before the signature has been verified. `install` does the same
//! with a package downloaded by hand.
//!
//! Nebbia runs `check` at startup and, if the user asks, `update
//! --wait-pid <its pid> --restart-profile <profile>` before quitting: the
//! updater downloads and verifies while Nebbia closes, waits for it to be
//! gone, installs, then starts it again. See docs/updates.md.

mod github;
mod install;
mod log;
mod verify;
mod version;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};

use crate::log::say;
use crate::version::Version;

/// Exit code of `check` when an update is available.
const EXIT_UPDATE_AVAILABLE: u8 = 10;
/// How long `update --wait-pid` waits for Nebbia to close.
const WAIT_FOR_EXIT: Duration = Duration::from_secs(600);

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
    /// Installation directory (default: the directory of this program).
    #[arg(long, global = true)]
    install_dir: Option<PathBuf>,
    /// GitHub repository the releases come from.
    #[arg(long, global = true, default_value = "troppofranco/nebbia")]
    repo: String,
    /// Also append messages to this file.
    #[arg(long, global = true)]
    log: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Say whether a newer release exists: if so, print its version on
    /// stdout and exit with code 10.
    Check,
    /// Download, verify and install the latest release if it is newer.
    Update(UpdateOpts),
    /// Verify a downloaded package against the built-in key.
    Verify(LocalPackage),
    /// Verify and install a downloaded package, if it is newer.
    Install(LocalPackage),
}

#[derive(clap::Args)]
struct UpdateOpts {
    /// Before installing, wait (up to 10 minutes) for this Nebbia process
    /// and its child processes to exit.
    #[arg(long)]
    wait_pid: Option<u32>,
    /// Then start Nebbia again with this profile, whether or not the
    /// installation succeeded.
    #[arg(long, requires = "wait_pid")]
    restart_profile: Option<PathBuf>,
}

#[derive(clap::Args)]
struct LocalPackage {
    /// The package, under its release file name
    /// (nebbia-<version>-linux-x86_64.tar.xz).
    package: PathBuf,
    /// Its signature (default: the package path with .minisig appended).
    #[arg(long)]
    signature: Option<PathBuf>,
}

impl LocalPackage {
    /// Reads and verifies the package; returns its version and contents.
    fn read_verified(&self) -> Result<(Version, Vec<u8>)> {
        let name = self
            .package
            .file_name()
            .and_then(|n| n.to_str())
            .context("the package path has no file name")?;
        let version = github::version_of_package(name)?;
        let signature_path = self.signature.clone().unwrap_or_else(|| {
            let mut p = self.package.clone().into_os_string();
            p.push(".minisig");
            p.into()
        });
        let signature = fs::read_to_string(&signature_path)
            .with_context(|| format!("reading {}", signature_path.display()))?;
        let package = fs::read(&self.package)
            .with_context(|| format!("reading {}", self.package.display()))?;
        check_signature(&version, name, &package, &signature)?;
        Ok((version, package))
    }
}

fn install_dir(arg: Option<PathBuf>) -> Result<PathBuf> {
    match arg {
        Some(dir) => Ok(dir),
        None => Ok(std::env::current_exe()?
            .parent()
            .context("this program has no directory")?
            .to_owned()),
    }
}

fn check_signature(version: &Version, name: &str, package: &[u8], signature: &str) -> Result<()> {
    let key = verify::release_key()?;
    let comment = verify::trusted_comment(&version.to_string(), name);
    verify::verify(&key, package, signature, &comment)?;
    say!("Signature of {name} verified.");
    Ok(())
}

/// Installs a verified package, if it is newer than the installation.
fn install_verified(install: &Path, version: &Version, package: &[u8]) -> Result<()> {
    ensure!(
        cfg!(target_os = "linux"),
        "installing updates is only supported on Linux for now (docs/platforms.md)"
    );
    let installed = install::installed_version(install)?;
    ensure!(
        *version > installed,
        "{version} is not newer than the installed {installed}"
    );
    #[cfg(target_os = "linux")]
    {
        let running = install::running_from(install)?;
        ensure!(
            running.is_empty(),
            "Nebbia is running (process {running:?}): close it and run the update again"
        );
    }
    install::replace(install, package, version)?;
    say!("Nebbia {version} installed in {}.", install.display());
    Ok(())
}

/// The latest release, if it is newer than `installed`.
fn newer_release(
    client: &github::Client,
    repo: &str,
    installed: &Version,
) -> Result<Option<github::Release>> {
    let release = client.latest(repo)?;
    if release.version <= *installed {
        say!(
            "Nebbia {installed} is up to date (latest: {}).",
            release.version
        );
        return Ok(None);
    }
    say!(
        "Nebbia {installed} installed, {} available.",
        release.version
    );
    Ok(Some(release))
}

/// Downloads and verifies the newer release, if there is one.
fn download(install: &Path, repo: &str) -> Result<Option<(Version, Vec<u8>)>> {
    let installed = install::installed_version(install)?;
    // Fail early, before any download, if this build has no key.
    verify::release_key()?;
    let client = github::Client::new();
    let Some(release) = newer_release(&client, repo, &installed)? else {
        return Ok(None);
    };
    let signature = client.signature(&release)?;
    let package = client.package(&release)?;
    check_signature(
        &release.version,
        &release.package_name,
        &package,
        &signature,
    )?;
    Ok(Some((release.version, package)))
}

fn update(install: &Path, repo: &str, opts: UpdateOpts) -> Result<()> {
    let downloaded = download(install, repo);
    let Some(pid) = opts.wait_pid else {
        if let Some((version, package)) = downloaded? {
            install_verified(install, &version, &package)?;
        }
        return Ok(());
    };
    // Nebbia is quitting. Whatever happened so far, wait for it and start
    // it again if asked, so a failed update never leaves the user without
    // a browser.
    // If Nebbia did not close, nothing is installed (its files are in use),
    // but it is still started again below.
    let result = install::wait_until_closed(install, pid, WAIT_FOR_EXIT).and_then(|()| {
        downloaded.and_then(|found| match found {
            Some((version, package)) => install_verified(install, &version, &package),
            None => Ok(()),
        })
    });
    if let Err(e) = &result {
        say!("Update failed: {e:#}");
    }
    if let Some(profile) = opts.restart_profile {
        install::start(install, &profile)?;
        say!("Nebbia started again.");
    }
    result
}

fn run(cli: Cli) -> Result<ExitCode> {
    if let Some(path) = &cli.log {
        log::to_file(path).with_context(|| format!("opening {}", path.display()))?;
    }
    let install = install_dir(cli.install_dir)?;
    match cli.cmd {
        Cmd::Verify(local) => {
            local.read_verified()?;
        }
        Cmd::Install(local) => {
            let (version, package) = local.read_verified()?;
            install_verified(&install, &version, &package)?;
        }
        Cmd::Check => {
            let installed = install::installed_version(&install)?;
            if let Some(release) = newer_release(&github::Client::new(), &cli.repo, &installed)? {
                let _ = writeln!(std::io::stdout(), "{}", release.version);
                return Ok(ExitCode::from(EXIT_UPDATE_AVAILABLE));
            }
        }
        Cmd::Update(opts) => update(&install, &cli.repo, opts)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            say!("nebbia-updater: error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
