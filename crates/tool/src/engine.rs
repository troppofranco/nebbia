// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `engine/` source tree: fetch, patch, reset, status.
//!
//! `engine/` is a git repository whose first commit (tagged
//! `upstream-<version>`) is the pristine Firefox source. Each patch in
//! `patches/` is applied on top as one commit authored by nb-tool, so the
//! patch set can always be re-applied from scratch.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use crate::git::{Git, TOOL_EMAIL};
use crate::project::{Project, SOURCE_HOSTS};
use crate::{addons, assets, branding, download, extract};

/// Untracked paths in `engine/` that build tooling creates.
const ENGINE_EXCLUDES: &str = "\
# Written by nb-tool: build outputs inside the source tree.
/obj-*/
__pycache__/
*.pyc
";

/// Subject of the commit `apply` makes for the generated branding.
const BRANDING_SUBJECT: &str = "nb: branding (generated from branding/, prefs/ and addons.json)";

pub fn fetch(project: &Project, force: bool) -> Result<()> {
    let up = &project.upstream;
    let engine = project.engine_dir();
    if engine.exists() {
        ensure!(
            force,
            "{} already exists. `nb-tool fetch --force` deletes it, including any \
             local change and the objdir inside it.",
            engine.display()
        );
        eprintln!("Removing {}", engine.display());
        fs::remove_dir_all(&engine)?;
    }

    let tarball = ensure_tarball(project)?;
    eprintln!("Extracting {}", tarball.display());
    extract::extract_tar_xz(&tarball, &project.engine_staging_dir(), &engine)?;

    eprintln!("Creating the baseline commit (this takes a few minutes)");
    init_engine_repo(&engine, &up.version, &up.base_tag())?;
    eprintln!(
        "Firefox {} is in {} (tag {}). Next: `nb-tool apply`.",
        up.version,
        engine.display(),
        up.base_tag()
    );
    Ok(())
}

/// Returns the path of the verified tarball, downloading it if the cache
/// holds no copy with the pinned hash.
fn ensure_tarball(project: &Project) -> Result<PathBuf> {
    let up = &project.upstream;
    let cache = project.cache_dir();
    fs::create_dir_all(&cache)?;
    let path = cache.join(up.tarball_name());
    download::fetch_verified(&up.source.url, SOURCE_HOSTS, &up.source.sha256, &path)?;
    Ok(path)
}

fn init_engine_repo(engine: &Path, version: &str, base_tag: &str) -> Result<Git> {
    let git = Git::init(engine)?;
    let exclude = git.git_dir().join("info").join("exclude");
    fs::create_dir_all(exclude.parent().unwrap_or(engine))?;
    fs::write(&exclude, ENGINE_EXCLUDES)?;
    // --force: commit the tarball exactly as shipped, even files that an
    // in-tree .gitignore would hide, so patches can touch any of them.
    git.run(["add", "--all", "--force", "."])?;
    git.run([
        "commit",
        "-q",
        "--no-verify",
        "-m",
        &format!("Firefox {version} (upstream source)"),
    ])?;
    git.run(["tag", base_tag])?;
    Ok(git)
}

/// Patches in `dir`, in application order. Names must look like
/// `0001-short-description.patch`; other files (README, .gitkeep) are ignored.
pub fn list_patches(dir: &Path) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut patches = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".patch") {
            continue;
        }
        ensure!(
            is_valid_patch_name(name),
            "bad patch name {name:?}: expected NNNN-lowercase-words.patch"
        );
        patches.push(path);
    }
    patches.sort();
    for pair in patches.windows(2) {
        let number = |p: &Path| p.file_name().map(|n| n.to_string_lossy()[..4].to_owned());
        ensure!(
            number(&pair[0]) != number(&pair[1]),
            "two patches share the number {:?}",
            number(&pair[0]).unwrap_or_default()
        );
    }
    Ok(patches)
}

fn is_valid_patch_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".patch") else {
        return false;
    };
    let (number, rest) = stem.split_at_checked(4).unwrap_or(("", ""));
    number.chars().all(|c| c.is_ascii_digit())
        && number.len() == 4
        && rest.len() > 1
        && rest.starts_with('-')
        && rest[1..]
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `reject`: when a patch does not apply, apply the hunks that do and leave
/// `.rej` files for the others (docs/rebase.md), instead of stopping clean.
pub fn apply(project: &Project, reject: bool) -> Result<()> {
    let patches = list_patches(&project.patches_dir())?;
    // Download before touching engine/, so a network error leaves it as is.
    let addons = addons::fetch_all(project)?;
    let prefs = project.prefs_file();
    let extras = branding::Extras {
        prefs: &prefs,
        addons: &addons,
    };
    let applied = apply_patches(
        &project.engine_dir(),
        &project.upstream.base_tag(),
        Some((&project.branding_dir(), &extras)),
        &patches,
        reject,
    )?;
    eprintln!(
        "{applied} patch(es) applied on top of Firefox {}.",
        project.upstream.version
    );
    Ok(())
}

/// Resets `engine` to `base_tag`, installs the branding generated from
/// `branding` and its extras (if given) as one commit, then applies `patches` in order, one
/// commit each. Refuses to run if that would throw away work that is not in
/// `branding/` or `patches/`.
fn apply_patches(
    engine: &Path,
    base_tag: &str,
    branding: Option<(&Path, &branding::Extras)>,
    patches: &[PathBuf],
    reject: bool,
) -> Result<usize> {
    let git = Git::open(engine)?;
    ensure!(
        git.has_ref(base_tag),
        "tag {base_tag} not found in engine/: run `nb-tool fetch --force`"
    );
    ensure!(
        git.is_clean()?,
        "engine/ has uncommitted changes. Save them as a patch, or discard them \
         with `nb-tool reset --discard-changes`."
    );
    ensure!(
        git.authors_since(base_tag)?.iter().all(|a| a == TOOL_EMAIL),
        "engine/ has commits that were not made by nb-tool. Save them as patches \
         first, or discard them with `nb-tool reset --discard-changes`."
    );
    git.run(["reset", "-q", "--hard", base_tag])?;

    if let Some((src, extras)) = branding {
        eprintln!(
            "  installing branding into {}",
            branding::ENGINE_BRANDING_DIR
        );
        branding::install(src, extras, engine)?;
        git.run(["add", "--force", "--", branding::ENGINE_BRANDING_DIR])?;
        let replaced = assets::install(src, engine)?;
        eprintln!("  replaced {} branded image(s)", replaced.len());
        for chunk in replaced.chunks(100) {
            let mut args = vec!["add", "--"];
            args.extend(chunk.iter().map(String::as_str));
            git.run(args)?;
        }
        git.run(["commit", "-q", "--no-verify", "-m", BRANDING_SUBJECT])?;
    }

    for patch in patches {
        let name = patch
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        eprintln!("  applying {name}");
        // `git apply` is atomic: on failure nothing is changed, so engine/
        // stays at the previous patch.
        if let Err(e) = git.run([
            "apply".as_ref(),
            "--index".as_ref(),
            "--whitespace=nowarn".as_ref(),
            patch.as_os_str(),
        ]) {
            if !reject {
                bail!(
                    "patch {name} does not apply. engine/ is left with the patches before it.\n{e:#}\n\
                     To fix it: `nb-tool reset --discard-changes && nb-tool apply --reject`."
                );
            }
            // Fails when hunks are rejected; what matters is the tree it leaves.
            let partial = git.run([
                "apply".as_ref(),
                "--reject".as_ref(),
                "--whitespace=nowarn".as_ref(),
                patch.as_os_str(),
            ]);
            bail!(
                "patch {name} does not apply cleanly: the hunks that apply are in engine/, \
                 the others are in the *.rej files next to their targets.\n{}\n\
                 Port them by hand, delete the .rej files, then `nb-tool refresh {name}`.",
                partial.err().map(|e| format!("{e:#}")).unwrap_or_default()
            );
        }
        git.run(["commit", "-q", "--no-verify", "-m", &name])
            .with_context(|| format!("committing {name} (is the patch empty?)"))?;
    }
    Ok(patches.len())
}

/// Rewrites `patches/<name>` from the uncommitted changes of `engine/`, after
/// a conflict was resolved by hand: keeps the patch's header, replaces its
/// diff. `engine/` must be at the patch before it.
pub fn refresh(project: &Project, name: &str) -> Result<()> {
    let patches = list_patches(&project.patches_dir())?;
    let path = refresh_patch(&project.engine_dir(), &patches, name)?;
    eprintln!(
        "{} rewritten. Next: `nb-tool reset --discard-changes && nb-tool apply`.",
        path.display()
    );
    Ok(())
}

fn refresh_patch(engine: &Path, patches: &[PathBuf], name: &str) -> Result<PathBuf> {
    let index = patches
        .iter()
        .position(|p| p.file_name().is_some_and(|n| n == name))
        .with_context(|| format!("no patch named {name} in patches/"))?;
    let git = Git::open(engine)?;
    let head = git.run(["log", "-1", "--format=%s"])?;
    let expected = match index.checked_sub(1) {
        Some(i) => patches[i]
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        None => BRANDING_SUBJECT.to_owned(),
    };
    ensure!(
        head.trim() == expected,
        "engine/ is at {:?}, but {name} goes on top of {expected:?}",
        head.trim()
    );
    let leftovers: Vec<String> = git
        .run(["ls-files", "--others", "--exclude-standard"])?
        .lines()
        .filter(|f| f.ends_with(".rej") || f.ends_with(".orig"))
        .map(str::to_owned)
        .collect();
    ensure!(
        leftovers.is_empty(),
        "resolve and delete these first: {}",
        leftovers.join(", ")
    );
    git.run(["add", "--all"])?;
    // The same format whatever the user's git config (external diff tools,
    // colours, no prefixes), and binary changes as applicable patches.
    let diff = git.run([
        "diff",
        "--cached",
        "--no-ext-diff",
        "--no-color",
        "--binary",
        "--src-prefix=a/",
        "--dst-prefix=b/",
    ])?;
    ensure!(!diff.trim().is_empty(), "engine/ has no changes for {name}");
    let path = &patches[index];
    let old = fs::read_to_string(path)?;
    let header = old.find("diff --git").map_or("", |at| &old[..at]);
    fs::write(path, format!("{header}{diff}"))?;
    Ok(path.clone())
}

pub fn reset(project: &Project, discard_changes: bool) -> Result<()> {
    let git = Git::open(&project.engine_dir())?;
    let base = project.upstream.base_tag();
    let has_foreign_commits = git.authors_since(&base)?.iter().any(|a| a != TOOL_EMAIL);
    if !discard_changes {
        ensure!(
            git.is_clean()?,
            "engine/ has uncommitted changes; pass --discard-changes to drop them"
        );
        ensure!(
            !has_foreign_commits,
            "engine/ has commits not made by nb-tool; pass --discard-changes to drop them"
        );
    }
    git.run(["reset", "-q", "--hard", &base])?;
    // No -x: ignored paths such as the objdir are kept.
    git.run(["clean", "-q", "-fd"])?;
    eprintln!("engine/ reset to {base}.");
    Ok(())
}

pub fn status(project: &Project) -> Result<()> {
    let up = &project.upstream;
    println!("upstream: Firefox {} ({})", up.version, up.tarball_name());
    let engine = project.engine_dir();
    let Ok(git) = Git::open(&engine) else {
        println!("engine:   not fetched");
        return Ok(());
    };
    let base = up.base_tag();
    if !git.has_ref(&base) {
        println!(
            "engine:   fetched for another version (no tag {base}); run `nb-tool fetch --force`"
        );
        return Ok(());
    }
    let applied = git.subjects_since(&base)?;
    let available = list_patches(&project.patches_dir())?.len();
    let patches = applied.iter().filter(|s| *s != BRANDING_SUBJECT).count();
    println!("engine:   {patches} of {available} patch(es) applied");
    for subject in applied {
        println!("          {subject}");
    }
    if !git.is_clean()? {
        println!("          (uncommitted changes)");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_names() {
        assert!(is_valid_patch_name("0001-branding.patch"));
        assert!(is_valid_patch_name("0420-disable-telemetry-2.patch"));
        assert!(!is_valid_patch_name("1-branding.patch"));
        assert!(!is_valid_patch_name("0001_branding.patch"));
        assert!(!is_valid_patch_name("0001-Branding.patch"));
        assert!(!is_valid_patch_name("0001-.patch"));
        assert!(!is_valid_patch_name("0001.patch"));
    }

    #[test]
    fn lists_patches_in_order() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["0002-b.patch", "0001-a.patch", "README.md", "0010-c.patch"] {
            fs::write(dir.path().join(name), "").unwrap();
        }
        let names: Vec<_> = list_patches(dir.path())
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["0001-a.patch", "0002-b.patch", "0010-c.patch"]);
    }

    #[test]
    fn rejects_duplicate_numbers() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("0001-a.patch"), "").unwrap();
        fs::write(dir.path().join("0001-b.patch"), "").unwrap();
        assert!(list_patches(dir.path()).is_err());
    }

    const GOOD: &str = "\
diff --git a/hello.txt b/hello.txt
--- a/hello.txt
+++ b/hello.txt
@@ -1 +1 @@
-hello
+hello nb
";

    const CONFLICT: &str = "\
diff --git a/hello.txt b/hello.txt
--- a/hello.txt
+++ b/hello.txt
@@ -1 +1 @@
-something else
+nope
";

    fn engine_with_patches(patches: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf, Vec<PathBuf>) {
        let dir = tempfile::tempdir().unwrap();
        let engine = dir.path().join("engine");
        fs::create_dir(&engine).unwrap();
        fs::write(engine.join("hello.txt"), "hello\n").unwrap();
        init_engine_repo(&engine, "1.0", "upstream-1.0").unwrap();
        let pdir = dir.path().join("patches");
        fs::create_dir(&pdir).unwrap();
        for (name, body) in patches {
            fs::write(pdir.join(name), body).unwrap();
        }
        let list = list_patches(&pdir).unwrap();
        (dir, engine, list)
    }

    #[test]
    fn applies_and_reapplies() {
        let (_dir, engine, patches) = engine_with_patches(&[("0001-greet.patch", GOOD)]);
        assert_eq!(
            apply_patches(&engine, "upstream-1.0", None, &patches, false).unwrap(),
            1
        );
        assert_eq!(
            fs::read_to_string(engine.join("hello.txt")).unwrap(),
            "hello nb\n"
        );
        // Running it again starts from the base, so it is idempotent.
        assert_eq!(
            apply_patches(&engine, "upstream-1.0", None, &patches, false).unwrap(),
            1
        );
        let git = Git::open(&engine).unwrap();
        assert_eq!(
            git.subjects_since("upstream-1.0").unwrap(),
            ["0001-greet.patch"]
        );
    }

    #[test]
    fn reports_conflicting_patch() {
        let (_dir, engine, patches) =
            engine_with_patches(&[("0001-greet.patch", GOOD), ("0002-broken.patch", CONFLICT)]);
        let err = format!(
            "{:#}",
            apply_patches(&engine, "upstream-1.0", None, &patches, false).unwrap_err()
        );
        assert!(err.contains("0002-broken.patch"), "{err}");
        assert!(err.contains("hello.txt"), "{err}");
        // The first patch stays applied and the tree is clean.
        let git = Git::open(&engine).unwrap();
        assert!(git.is_clean().unwrap());
        assert_eq!(
            git.subjects_since("upstream-1.0").unwrap(),
            ["0001-greet.patch"]
        );
    }

    #[test]
    fn rejects_then_refreshes() {
        let partly = format!(
            "Why this patch exists.\n\n{CONFLICT}\
diff --git a/new.txt b/new.txt
new file mode 100644
--- /dev/null
+++ b/new.txt
@@ -0,0 +1 @@
+new
"
        );
        let (_dir, engine, patches) =
            engine_with_patches(&[("0001-greet.patch", GOOD), ("0002-broken.patch", &partly)]);
        assert!(apply_patches(&engine, "upstream-1.0", None, &patches, true).is_err());
        assert_eq!(fs::read_to_string(engine.join("new.txt")).unwrap(), "new\n");
        assert!(engine.join("hello.txt.rej").is_file());
        // Not while a .rej is left.
        assert!(refresh_patch(&engine, &patches, "0002-broken.patch").is_err());
        fs::remove_file(engine.join("hello.txt.rej")).unwrap();
        fs::write(engine.join("hello.txt"), "hello nb, ported\n").unwrap();
        refresh_patch(&engine, &patches, "0002-broken.patch").unwrap();
        let text = fs::read_to_string(&patches[1]).unwrap();
        assert!(
            text.starts_with("Why this patch exists.\n\ndiff --git"),
            "{text}"
        );
        assert!(text.contains("+hello nb, ported") && text.contains("+new"));
        // The refreshed series applies.
        let git = Git::open(&engine).unwrap();
        git.run(["reset", "-q", "--hard"]).unwrap();
        git.run(["clean", "-q", "-fd"]).unwrap();
        assert_eq!(
            apply_patches(&engine, "upstream-1.0", None, &patches, false).unwrap(),
            2
        );
        // refresh needs engine/ at the patch before.
        assert!(refresh_patch(&engine, &patches, "0002-broken.patch").is_err());
    }

    #[test]
    fn refuses_to_drop_local_changes() {
        let (_dir, engine, patches) = engine_with_patches(&[("0001-greet.patch", GOOD)]);
        fs::write(engine.join("hello.txt"), "local edit\n").unwrap();
        assert!(apply_patches(&engine, "upstream-1.0", None, &patches, false).is_err());
        assert_eq!(
            fs::read_to_string(engine.join("hello.txt")).unwrap(),
            "local edit\n"
        );
    }

    #[test]
    fn objdir_is_ignored() {
        let (_dir, engine, _) = engine_with_patches(&[]);
        fs::create_dir(engine.join("obj-nb-linux-dev")).unwrap();
        fs::write(engine.join("obj-nb-linux-dev/x.o"), "").unwrap();
        assert!(Git::open(&engine).unwrap().is_clean().unwrap());
    }
}
