// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Images of the Firefox source that show Firefox's mascot or a Firefox or
//! Mozilla logo.
//!
//! `branding/assets.txt` lists each one with what replaces it: an SVG under
//! `branding/` (rendered to PNG for raster targets), another engine file, or
//! `keep` and a reason. `install` writes the replacements into `engine/`
//! during the branding commit; `audit` finds images whose file name looks
//! branded and that the list does not cover, so a new upstream image cannot
//! slip through a rebase. The replaced files stay at their paths, so no
//! patch has to change a reference.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

use crate::branding::render_png;

/// Manifest file inside the repository's `branding/` directory.
pub const MANIFEST: &str = "assets.txt";

/// File-name fragments (lowercase) that mark an image as possibly branded.
const NAME_PATTERNS: &[&str] = &["kit-", "fox", "firefox", "mozilla", "mdn"];
const IMAGE_EXTS: &[&str] = &["svg", "png", "webp", "avif", "jpg", "jpeg", "gif", "ico"];
/// Engine directories scanned by `audit`.
const ROOTS: &[&str] = &["browser", "toolkit"];
/// Directory names `audit` does not enter: tests and documentation are not
/// shipped.
const SKIP_DIRS: &[&str] = &["test", "tests", "docs", "storybook"];
/// Firefox's own branding directories, replaced as a whole by ours.
const SKIP_PATHS: &[&str] = &["browser/branding"];

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// An SVG under `branding/`.
    File(String),
    /// Another file of the engine, copied as is.
    Engine(String),
    /// Left as it is, for the given reason.
    Keep(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    /// Path relative to `engine/`.
    pub target: String,
    pub source: Source,
    /// Pixel size, for raster targets (PNG, WebP, GIF...).
    pub size: Option<(u32, u32)>,
}

fn is_raster(path: &str) -> bool {
    let ext = extension(path);
    ext != "svg"
}

fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

pub fn parse(text: &str) -> Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let ctx = || format!("{MANIFEST} line {}", n + 1);
        let mut words = line.split_whitespace();
        let (Some(target), Some(source)) = (words.next(), words.next()) else {
            bail!("{}: expected <engine path> <replacement>", ctx());
        };
        ensure!(
            seen.insert(target.to_owned()),
            "{}: {target} is listed twice",
            ctx()
        );
        let rest: Vec<&str> = words.collect();
        let raster = is_raster(target);
        let (source, size) = if source == "keep" {
            ensure!(!rest.is_empty(), "{}: keep needs a reason", ctx());
            (Source::Keep(rest.join(" ")), None)
        } else {
            let size = match rest.as_slice() {
                [] => None,
                [s] => Some(parse_size(s).with_context(|| format!("{}: bad size {s:?}", ctx()))?),
                _ => bail!("{}: unexpected text after the replacement", ctx()),
            };
            let source = match source.strip_prefix("engine:") {
                Some(path) => {
                    ensure!(
                        extension(path) == extension(target) && size.is_none(),
                        "{}: an engine: replacement must have the target's format and no size",
                        ctx()
                    );
                    Source::Engine(path.to_owned())
                }
                None => {
                    ensure!(
                        extension(source) == "svg",
                        "{}: replacement must be an SVG",
                        ctx()
                    );
                    ensure!(
                        raster == size.is_some(),
                        "{}: give a size for raster targets, and only for them",
                        ctx()
                    );
                    Source::File(source.to_owned())
                }
            };
            (source, size)
        };
        entries.push(Entry {
            target: target.to_owned(),
            source,
            size,
        });
    }
    Ok(entries)
}

pub fn read_manifest(branding: &Path) -> Result<Vec<Entry>> {
    let path = branding.join(MANIFEST);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    parse(&text)
}

/// Writes the replacements into `engine` and returns the paths it changed
/// (relative to `engine`).
pub fn install(branding: &Path, engine: &Path) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    for entry in read_manifest(branding)? {
        let target = engine.join(&entry.target);
        ensure!(
            target.is_file(),
            "{} not found in engine/: upstream moved or removed it, update branding/{MANIFEST}",
            entry.target
        );
        let data = match &entry.source {
            Source::Keep(_) => continue,
            Source::Engine(path) => {
                fs::read(engine.join(path)).with_context(|| format!("reading engine/{path}"))?
            }
            Source::File(path) => {
                let svg = fs::read(branding.join(path))
                    .with_context(|| format!("reading branding/{path}"))?;
                match entry.size {
                    Some((w, h)) => render_png(&svg, w, h)
                        .with_context(|| format!("rendering {}", entry.target))?,
                    None => svg,
                }
            }
        };
        fs::write(&target, data).with_context(|| format!("writing {}", target.display()))?;
        changed.push(entry.target);
    }
    Ok(changed)
}

fn looks_branded(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    IMAGE_EXTS.contains(&extension(&name).as_str())
        && NAME_PATTERNS.iter().any(|p| name.contains(p))
}

fn walk(engine: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let dir = engine.join(rel);
    for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{rel}/{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) && !SKIP_PATHS.contains(&path.as_str()) {
                walk(engine, &path, out)?;
            }
        } else if kind.is_file() && looks_branded(&name) {
            out.push(path);
        }
    }
    Ok(())
}

/// Images under `engine` whose file name looks branded and that `entries`
/// does not list, sorted.
pub fn unlisted(engine: &Path, entries: &[Entry]) -> Result<Vec<String>> {
    let listed: HashSet<&str> = entries.iter().map(|e| e.target.as_str()).collect();
    let mut found = Vec::new();
    for root in ROOTS {
        walk(engine, root, &mut found)?;
    }
    found.retain(|p| !listed.contains(p.as_str()));
    found.sort();
    Ok(found)
}

/// Prints the unlisted images and returns how many there are.
pub fn audit(branding: &Path, engine: &Path) -> Result<usize> {
    let entries = read_manifest(branding)?;
    let found = unlisted(engine, &entries)?;
    for path in &found {
        println!("{path}: image not in branding/{MANIFEST}");
    }
    eprintln!(
        "{} branded-looking image(s) not covered, {} listed",
        found.len(),
        entries.len()
    );
    Ok(found.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST_TEXT: &str = "\
# comment
a/kit-happy.svg  assets/ill.svg
a/fox.png  assets/ill.svg  10x8
a/firefox-view.svg  keep  generic icon
a/mozilla-logo.svg  engine:a/avatar.svg
";

    #[test]
    fn parses_entries() {
        let e = parse(MANIFEST_TEXT).unwrap();
        assert_eq!(e.len(), 4);
        assert_eq!(e[1].size, Some((10, 8)));
        assert_eq!(e[2].source, Source::Keep("generic icon".into()));
        assert_eq!(e[3].source, Source::Engine("a/avatar.svg".into()));
    }

    #[test]
    fn rejects_bad_lines() {
        for bad in [
            "a/x.png  assets/i.svg",                        // raster without size
            "a/x.svg  assets/i.svg  4x4",                   // size on an SVG target
            "a/x.svg  keep",                                // keep without a reason
            "a/x.svg  assets/i.png",                        // non-SVG replacement
            "a/x.svg  engine:a/y.png",                      // engine file of another format
            "a/x.svg  assets/i.svg\na/x.svg  assets/i.svg", // duplicate
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn installs_and_audits() {
        let tmp = std::env::temp_dir().join(format!("nb-assets-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let (branding, engine) = (tmp.join("branding"), tmp.join("engine"));
        for dir in [
            branding.join("assets"),
            engine.join("a"),
            engine.join("browser/x/tests"),
            engine.join("browser/branding/official"),
            engine.join("toolkit"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>"#;
        fs::write(branding.join("assets/ill.svg"), svg).unwrap();
        fs::write(branding.join(MANIFEST), MANIFEST_TEXT).unwrap();
        for f in [
            "kit-happy.svg",
            "fox.png",
            "firefox-view.svg",
            "mozilla-logo.svg",
        ] {
            fs::write(engine.join("a").join(f), "old").unwrap();
        }
        fs::write(engine.join("a/avatar.svg"), "avatar").unwrap();
        fs::write(engine.join("browser/x/kit-new.svg"), "new").unwrap();
        fs::write(engine.join("browser/x/tests/fox.svg"), "test").unwrap();
        fs::write(engine.join("browser/branding/official/firefox.png"), "b").unwrap();
        fs::write(engine.join("toolkit/plain.svg"), "p").unwrap();

        let changed = install(&branding, &engine).unwrap();
        assert_eq!(changed.len(), 3);
        assert_eq!(
            fs::read_to_string(engine.join("a/kit-happy.svg")).unwrap(),
            svg
        );
        assert_eq!(
            fs::read_to_string(engine.join("a/mozilla-logo.svg")).unwrap(),
            "avatar"
        );
        assert_eq!(
            fs::read_to_string(engine.join("a/firefox-view.svg")).unwrap(),
            "old"
        );
        let png = fs::read(engine.join("a/fox.png")).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 10);

        // `a/` is not scanned; browser/x/kit-new.svg is the only miss.
        let entries = read_manifest(&branding).unwrap();
        assert_eq!(
            unlisted(&engine, &entries).unwrap(),
            ["browser/x/kit-new.svg"]
        );

        fs::remove_file(engine.join("a/fox.png")).unwrap();
        assert!(install(&branding, &engine).is_err());
        fs::remove_dir_all(&tmp).unwrap();
    }
}
