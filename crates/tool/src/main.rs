// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! nb-tool: fetches the pinned Firefox source, applies the patch set and
//! drives `mach`.

mod download;
mod engine;
mod extract;
mod git;
mod hash;
mod mach;
mod project;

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
    Apply,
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
        Cmd::Apply => engine::apply(&project),
        Cmd::Reset { discard_changes } => engine::reset(&project, discard_changes),
        Cmd::Status => engine::status(&project),
        Cmd::Build { opts } => opts.run(&project, Some("build")),
        Cmd::Run { opts } => opts.run(&project, Some("run")),
        Cmd::Mach { opts } => opts.run(&project, None),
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
