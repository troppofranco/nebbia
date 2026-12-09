// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `nb-tool net-audit`: runs the `net-audit` crate and prints its report.

use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use net_audit::allowlist::Allowlist;

pub fn run(
    binary: &Path,
    seconds: u64,
    forward: bool,
    allowlist_path: &Path,
    report_only: bool,
    out: Option<&Path>,
) -> Result<()> {
    let text = fs::read_to_string(allowlist_path)
        .with_context(|| format!("reading {}", allowlist_path.display()))?;
    let allowlist = Allowlist::parse(&text)?;
    let opts = net_audit::Options {
        binary: binary.to_path_buf(),
        duration: Duration::from_secs(seconds),
        forward,
    };
    let seen = net_audit::observe(&opts)?;
    let report = net_audit::report(&seen, &allowlist);
    let mut text = format!(
        "net-audit of `{}`: {} host(s), {}s per scenario, {}.\n\n",
        binary.display(),
        seen.len(),
        seconds,
        if forward {
            "connections forwarded"
        } else {
            "connections refused (offline)"
        }
    );
    for line in &report.lines {
        text.push_str(line);
        text.push('\n');
    }
    print!("{text}");
    if let Some(out) = out {
        fs::write(out, &text).with_context(|| format!("writing {}", out.display()))?;
    }
    for entry in net_audit::unused_entries(&seen, &allowlist) {
        eprintln!("note: allowlist entry {entry} was not contacted in this run");
    }
    eprintln!("{} host(s) not in the allowlist", report.not_allowed);
    ensure!(
        report_only || report.not_allowed == 0,
        "net-audit failed: hosts outside {}",
        allowlist_path.display()
    );
    Ok(())
}
