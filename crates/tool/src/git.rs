// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Thin wrapper around the `git` binary for the repository in `engine/`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// Identity used for the commits nb-tool creates in `engine/`.
pub const TOOL_NAME: &str = "nb-tool";
pub const TOOL_EMAIL: &str = "nb-tool@localhost";

pub struct Git {
    dir: PathBuf,
}

impl Git {
    /// Creates a new repository in `dir`.
    pub fn init(dir: &Path) -> Result<Self> {
        let git = Self {
            dir: dir.to_path_buf(),
        };
        git.run(["init", "-q", "-b", "main"])?;
        Ok(git)
    }

    /// Opens the repository in `dir`. Fails unless `dir` itself has a `.git`
    /// directory, so commands never fall through to an enclosing repository.
    pub fn open(dir: &Path) -> Result<Self> {
        ensure!(
            dir.join(".git").is_dir(),
            "{} is not a git repository: run `nb-tool fetch` first",
            dir.display()
        );
        Ok(Self {
            dir: dir.to_path_buf(),
        })
    }

    pub fn git_dir(&self) -> PathBuf {
        self.dir.join(".git")
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&self.dir);
        // Deterministic behaviour regardless of the user's git config:
        // no hooks, no signing, no line-ending conversion, fixed identity.
        for setting in [
            "core.hooksPath=/dev/null",
            "core.autocrlf=false",
            "commit.gpgsign=false",
            "tag.gpgsign=false",
            "advice.detachedHead=false",
        ] {
            cmd.args(["-c", setting]);
        }
        cmd.args(["-c", &format!("user.name={TOOL_NAME}")]);
        cmd.args(["-c", &format!("user.email={TOOL_EMAIL}")]);
        for var in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            cmd.env_remove(var);
        }
        if let Some(parent) = self.dir.parent() {
            cmd.env("GIT_CEILING_DIRECTORIES", parent);
        }
        cmd
    }

    /// Runs git and returns its stdout. On failure the error carries stderr.
    pub fn run<I, S>(&self, args: I) -> Result<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<_> = args.into_iter().map(|a| a.as_ref().to_owned()).collect();
        let output = self
            .command()
            .args(&args)
            .output()
            .context("running git (is it installed?)")?;
        ensure!(
            output.status.success(),
            "git {} failed:\n{}",
            args.iter()
                .map(|a| a.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" "),
            String::from_utf8_lossy(&output.stderr).trim_end()
        );
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn is_clean(&self) -> Result<bool> {
        Ok(self.run(["status", "--porcelain"])?.trim().is_empty())
    }

    pub fn has_ref(&self, name: &str) -> bool {
        self.run(["rev-parse", "--verify", "--quiet", name]).is_ok()
    }

    /// Author e-mails of the commits in `base..HEAD`.
    pub fn authors_since(&self, base: &str) -> Result<Vec<String>> {
        Ok(self
            .run(["log", "--format=%ae", &format!("{base}..HEAD")])?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    /// Subjects of the commits in `base..HEAD`, oldest first.
    pub fn subjects_since(&self, base: &str) -> Result<Vec<String>> {
        Ok(self
            .run(["log", "--reverse", "--format=%s", &format!("{base}..HEAD")])?
            .lines()
            .map(str::to_owned)
            .collect())
    }
}
