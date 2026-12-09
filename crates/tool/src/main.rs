// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! nb-tool: fetches the pinned Firefox source, applies the patch set and
//! drives `mach`.

mod addons;
mod assets;
mod audit;
mod branding;
mod download;
mod engine;
mod extract;
mod git;
mod hash;
mod icons;
mod mach;
mod netaudit;
mod package;
mod prefs;
mod project;
mod rebase;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::project::Project;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Download the Firefox source pinned in upstream.json, verify its
    /// SHA-256 and extract it into engine/ as a git repository.
    Fetch {
        /// Delete an existing engine/ (local changes and objdir included).
        #[arg(long)]
        force: bool,
    },
    /// Reset engine/ to the upstream source and apply patches/ in order.
    Apply {
        /// If a patch does not apply, apply the hunks that do and leave
        /// .rej files for the rest (docs/rebase.md).
        #[arg(long)]
        reject: bool,
    },
    /// Rewrite a patch from engine/'s uncommitted changes, after a conflict
    /// was resolved by hand (keeps its header).
    Refresh {
        /// File name in patches/, e.g. 0201-ui-layout-stylesheet.patch.
        patch: String,
    },
    /// Move upstream.json to a newer Firefox release, verifying Mozilla's
    /// signed SHA256SUMS with the pinned key (docs/rebase.md).
    Rebase {
        /// Version to move to (default: the latest stable release).
        #[arg(long)]
        version: Option<String>,
        /// Only say whether a newer release exists (exit code 10 if so).
        #[arg(long)]
        check: bool,
        /// Then fetch it (deleting engine/, objdir included) and apply the
        /// patches.
        #[arg(long, conflicts_with = "check")]
        apply: bool,
    },
    /// Reset engine/ to the pristine upstream source.
    Reset {
        /// Drop uncommitted changes and commits not made by nb-tool.
        #[arg(long)]
        discard_changes: bool,
    },
    /// Show the tracked version and the state of engine/.
    Status,
    /// Build with `mach build`.
    Build {
        #[command(flatten)]
        opts: MachOpts,
    },
    /// Start the built browser with `mach run`.
    Run {
        #[command(flatten)]
        opts: MachOpts,
    },
    /// Run any mach command with our mozconfig, e.g. `nb-tool mach -- package`.
    Mach {
        #[command(flatten)]
        opts: MachOpts,
    },
    /// Report user-visible strings that still say "Firefox" or "Mozilla"
    /// and are not in branding/audit-allowlist.txt, and images of engine/
    /// that look branded and are not in branding/assets.txt.
    AuditBranding {
        /// Directories to scan (default: the dist/bin of the default
        /// mozconfig's objdir).
        #[arg(long)]
        dir: Vec<PathBuf>,
        /// Allowlist file (default: branding/audit-allowlist.txt).
        #[arg(long)]
        allowlist: Option<PathBuf>,
        /// Record every illustration-sized image of engine/ as reviewed in
        /// branding/reviewed-images.txt. Only after looking at them.
        #[arg(long)]
        accept_images: bool,
    },
    /// Check that every pref in prefs/nebbia.js still exists in engine/.
    CheckPrefs {
        /// Preferences file (default: prefs/nebbia.js).
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Run the built browser headless through a logging proxy and check
    /// every host it contacts on its own against net/allowlist.txt.
    NetAudit {
        /// Browser executable (default: dist/bin/nebbia, else dist/bin/firefox,
        /// of the default mozconfig's objdir).
        #[arg(long)]
        binary: Option<PathBuf>,
        /// Seconds each scenario (first run, restart) lasts.
        #[arg(long, default_value_t = 120)]
        seconds: u64,
        /// Refuse every connection instead of forwarding it (nothing leaves
        /// the machine, but the browser sees a network that always fails).
        #[arg(long)]
        offline: bool,
        /// Allowlist file (default: net/allowlist.txt).
        #[arg(long)]
        allowlist: Option<PathBuf>,
        /// Print the report without failing on hosts that are not allowed
        /// (to record a baseline, e.g. of vanilla Firefox).
        #[arg(long)]
        report_only: bool,
        /// Also write the report (Markdown) to this file.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Make the release package: `mach package` with the release
    /// mozconfig, plus the version file and nebbia-updater (docs/updates.md).
    Package {
        /// Nebbia release number for this Firefox version (the 2 in
        /// 161.0.1-2).
        #[arg(long, required_unless_present = "tag", conflicts_with = "tag")]
        release: Option<u32>,
        /// Release tag (v161.0.1-2): its Firefox version must be the one in
        /// upstream.json.
        #[arg(long)]
        tag: Option<String>,
        /// Name of a file in mozconfigs/.
        #[arg(long, default_value = "linux-release")]
        mozconfig: String,
        /// nebbia-updater binary (default: target/release/nebbia-updater).
        #[arg(long)]
        updater: Option<PathBuf>,
        /// Output directory (default: dist/).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Reuse the archive of an earlier `mach package`.
        #[arg(long)]
        skip_mach: bool,
    },
    /// Branding assets (see docs/branding.md).
    #[command(subcommand)]
    Branding(BrandingCmd),
}

#[derive(Subcommand)]
enum BrandingCmd {
    /// Render the branding PNGs into a directory, to review them.
    Preview {
        /// Output directory.
        out: PathBuf,
    },
    /// Convert the text of an SVG to paths with the given font file (used
    /// to produce branding/wordmark.svg from branding/wordmark-source.svg).
    Outline {
        input: PathBuf,
        output: PathBuf,
        /// Font file (TTF/OTF/TTC) that provides the SVG's font family.
        #[arg(long)]
        font: PathBuf,
    },
}

#[derive(clap::Args)]
struct MachOpts {
    /// Name of a file in mozconfigs/ (default: linux-dev on Linux).
    #[arg(long)]
    mozconfig: Option<String>,
    /// Extra arguments passed to mach, after `--`.
    #[arg(last = true)]
    args: Vec<String>,
}

impl MachOpts {
    fn run(self, project: &Project, command: Option<&str>) -> Result<()> {
        let mozconfig = match self.mozconfig {
            Some(name) => name,
            None => mach::default_mozconfig()?.to_owned(),
        };
        let args: Vec<String> = command
            .map(str::to_owned)
            .into_iter()
            .chain(self.args)
            .collect();
        anyhow::ensure!(!args.is_empty(), "no mach command given");
        mach::mach(project, &mozconfig, &args)
    }
}

fn run(cli: Cli) -> Result<()> {
    let project = Project::discover(&std::env::current_dir()?)?;
    match cli.command {
        Cmd::Fetch { force } => engine::fetch(&project, force),
        Cmd::Apply { reject } => engine::apply(&project, reject),
        Cmd::Refresh { patch } => engine::refresh(&project, &patch),
        Cmd::Rebase {
            version,
            check,
            apply,
        } => match rebase::run(&project, version, check)? {
            rebase::Outcome::Verified => Ok(()),
            rebase::Outcome::UpToDate => {
                eprintln!(
                    "Firefox {} is the latest stable release.",
                    project.upstream.version
                );
                Ok(())
            }
            rebase::Outcome::Available(v) => {
                println!("{v}");
                eprintln!(
                    "Firefox {v} is out (Nebbia is on {}).",
                    project.upstream.version
                );
                std::process::exit(10);
            }
            rebase::Outcome::Updated(v) => {
                eprintln!("upstream.json and docs/building.md now point at Firefox {v}.");
                if !apply {
                    eprintln!(
                        "Next: `nb-tool fetch --force && nb-tool apply`, then check-prefs, \
                         audit-branding and a build (docs/rebase.md)."
                    );
                    return Ok(());
                }
                let project = Project::discover(&project.root)?;
                engine::fetch(&project, true)?;
                engine::apply(&project, false)?;
                prefs::run(&project.prefs_file(), &project.engine_dir())?;
                let images = assets::audit(&project.branding_dir(), &project.engine_dir())?;
                anyhow::ensure!(images == 0, "branding images to check after the rebase");
                eprintln!("Firefox {v}: patches apply, prefs exist, images checked. Next: build.");
                Ok(())
            }
        },
        Cmd::Reset { discard_changes } => engine::reset(&project, discard_changes),
        Cmd::Status => engine::status(&project),
        Cmd::Build { opts } => opts.run(&project, Some("build")),
        Cmd::Run { opts } => opts.run(&project, Some("run")),
        Cmd::Mach { opts } => opts.run(&project, None),
        Cmd::AuditBranding {
            accept_images: true,
            ..
        } => {
            let n = assets::accept(&project.branding_dir(), &project.engine_dir())?;
            eprintln!("{n} image(s) recorded in branding/{}", assets::REVIEWED);
            Ok(())
        }
        Cmd::AuditBranding { dir, allowlist, .. } => {
            let dirs = if dir.is_empty() {
                vec![project.objdir(mach::default_mozconfig()?)?.join("dist/bin")]
            } else {
                dir
            };
            let allowlist =
                allowlist.unwrap_or_else(|| project.branding_dir().join("audit-allowlist.txt"));
            let images = assets::audit(&project.branding_dir(), &project.engine_dir())?;
            audit::run(&dirs, &allowlist)?;
            anyhow::ensure!(images == 0, "branding audit failed: images to check");
            Ok(())
        }
        Cmd::Package {
            release,
            tag,
            mozconfig,
            updater,
            out,
            skip_mach,
        } => {
            let release = match (release, tag) {
                (Some(n), _) => n,
                (None, Some(tag)) => package::release_from_tag(&tag, &project.upstream.version)?,
                (None, None) => unreachable!("clap requires --release or --tag"),
            };
            anyhow::ensure!(release > 0, "release numbers start at 1");
            if !skip_mach {
                mach::mach(&project, &mozconfig, &["package".to_owned()])?;
            }
            let input = project
                .objdir(&mozconfig)?
                .join("dist")
                .join(package::mach_package_name(&project.upstream.version));
            let updater =
                updater.unwrap_or_else(|| project.root.join("target/release/nebbia-updater"));
            anyhow::ensure!(
                updater.is_file(),
                "{} not found: run `cargo build --release -p nebbia-updater` first",
                updater.display()
            );
            let version = format!("{}-{release}", project.upstream.version);
            let pkg = package::repack(
                &input,
                &updater,
                &version,
                &out.unwrap_or_else(|| project.root.join("dist")),
            )?;
            println!("{}", pkg.path.display());
            eprintln!(
                "Sign it with:\n  minisign -S -s <secret key> -m {} -t {:?}",
                pkg.path.display(),
                pkg.trusted_comment()
            );
            Ok(())
        }
        Cmd::CheckPrefs { file } => {
            let file = file.unwrap_or_else(|| project.prefs_file());
            prefs::run(&file, &project.engine_dir())
        }
        Cmd::NetAudit {
            binary,
            seconds,
            offline,
            allowlist,
            report_only,
            out,
        } => {
            let binary = match binary {
                Some(b) => b,
                None => {
                    let bin = project.objdir(mach::default_mozconfig()?)?.join("dist/bin");
                    ["nebbia", "firefox"]
                        .iter()
                        .map(|n| bin.join(n))
                        .find(|p| p.is_file())
                        .unwrap_or_else(|| bin.join("nebbia"))
                }
            };
            let allowlist = allowlist.unwrap_or_else(|| project.root.join("net/allowlist.txt"));
            netaudit::run(
                &binary,
                seconds,
                !offline,
                &allowlist,
                report_only,
                out.as_deref(),
            )
        }
        Cmd::Branding(BrandingCmd::Preview { out }) => {
            branding::preview(&project.branding_dir(), &out)
        }
        Cmd::Branding(BrandingCmd::Outline {
            input,
            output,
            font,
        }) => branding::outline(&input, &font, &output),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("nb-tool: error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
