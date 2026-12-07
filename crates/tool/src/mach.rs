// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running `mach` inside `engine/` with one of our mozconfigs.

use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::project::Project;

/// The mozconfig used when none is given on the command line.
pub fn default_mozconfig() -> Result<&'static str> {
    if cfg!(target_os = "linux") {
        Ok("linux-dev")
    } else {
        bail!("no default mozconfig for this platform yet: pass --mozconfig")
    }
}

pub fn mach(project: &Project, mozconfig: &str, args: &[String]) -> Result<()> {
    let engine = project.engine_dir();
    let mach = engine.join("mach");
    ensure!(
        mach.is_file(),
        "{} not found: run `nb-tool fetch` first",
        mach.display()
    );
    let mozconfig = project.mozconfig(mozconfig)?;
    eprintln!(
        "mach {} (MOZCONFIG={})",
        args.join(" "),
        mozconfig.display()
    );
    let status = Command::new(&mach)
        .args(args)
        .current_dir(&engine)
        .env("MOZCONFIG", &mozconfig)
        // mach's own build telemetry (python/mach/mach/telemetry.py).
        .env("DISABLE_TELEMETRY", "1")
        .status()
        .with_context(|| format!("running {}", mach.display()))?;
    ensure!(
        status.success(),
        "mach {} failed ({status})",
        args.join(" ")
    );
    Ok(())
}
