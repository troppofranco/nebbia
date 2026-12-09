// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `nb-tool audit-branding`: finds user-visible strings that still say
//! "Firefox" or "Mozilla".
//!
//! It reads the localized resources of a build (`.ftl`, `.properties`,
//! `.dtd`) and reports every message whose text contains one of those
//! words, unless the message is in `branding/audit-allowlist.txt`.
//! Comments are ignored; so are lowercase hosts such as `mozilla.org`.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

const WORDS: &[&str] = &["Firefox", "Mozilla"];

#[derive(Debug, PartialEq, Eq)]
pub struct Hit {
    /// Path relative to the scanned directory.
    pub file: String,
    pub line: usize,
    pub id: String,
    pub text: String,
}

/// Allowlist entries: either `message-id` (any file) or
/// `path/suffix.ftl:message-id`, each followed by a mandatory reason.
pub struct Allowlist {
    entries: BTreeMap<String, String>,
}

impl Allowlist {
    pub fn parse(text: &str) -> Result<Self> {
        let mut entries = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, reason) = line
                .split_once(char::is_whitespace)
                .map(|(k, r)| (k, r.trim()))
                .unwrap_or((line, ""));
            ensure!(
                !reason.is_empty(),
                "allowlist line {}: {key:?} has no reason",
                n + 1
            );
            entries.insert(key.to_owned(), reason.to_owned());
        }
        Ok(Self { entries })
    }

    fn matching_key(&self, hit: &Hit) -> Option<&str> {
        if let Some((key, _)) = self.entries.get_key_value(&hit.id) {
            return Some(key);
        }
        self.entries.keys().map(String::as_str).find(|key| {
            key.split_once(':').is_some_and(|(suffix, id)| {
                id == hit.id && (hit.file == suffix || hit.file.ends_with(&format!("/{suffix}")))
            })
        })
    }
}

pub struct Report {
    pub hits: Vec<Hit>,
    pub allowed: usize,
    pub unused: Vec<String>,
}

pub fn audit(dirs: &[PathBuf], allowlist: &Allowlist) -> Result<Report> {
    let mut all = Vec::new();
    for dir in dirs {
        ensure!(dir.is_dir(), "{} is not a directory", dir.display());
        let mut seen = HashSet::new();
        scan_dir(dir, dir, &mut seen, &mut all)?;
    }
    let mut used = HashSet::new();
    let mut hits = Vec::new();
    for hit in all {
        match allowlist.matching_key(&hit) {
            Some(key) => {
                used.insert(key.to_owned());
            }
            None => hits.push(hit),
        }
    }
    let allowed = used.len();
    let unused = allowlist
        .entries
        .keys()
        .filter(|k| !used.contains(*k))
        .cloned()
        .collect();
    Ok(Report {
        hits,
        allowed,
        unused,
    })
}

fn scan_dir(
    root: &Path,
    dir: &Path,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<Hit>,
) -> Result<()> {
    // Dev builds symlink dist/bin into the source tree: follow links, but
    // visit each real directory once.
    let real = fs::canonicalize(dir).with_context(|| format!("resolving {}", dir.display()))?;
    if !seen.insert(real) {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let Ok(meta) = fs::metadata(&path) else {
            continue; // dangling symlink
        };
        if meta.is_dir() {
            scan_dir(root, &path, seen, out)?;
            continue;
        }
        let Some(kind) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if !matches!(kind, "ftl" | "properties" | "dtd") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_default();
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();
        out.extend(scan_text(&rel, kind, &text));
    }
    Ok(())
}

/// Finds the messages of one resource file that contain a branded word.
pub fn scan_text(file: &str, kind: &str, text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut current_id = String::new();
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let value = match kind {
            "ftl" => {
                if trimmed.starts_with('#') {
                    continue;
                }
                if !line.starts_with(char::is_whitespace) {
                    if let Some((id, value)) = line.split_once('=') {
                        current_id = id.trim().to_owned();
                        value
                    } else {
                        line
                    }
                } else {
                    line
                }
            }
            "properties" => {
                if trimmed.starts_with('#') || trimmed.starts_with('!') {
                    continue;
                }
                let Some((id, value)) = line.split_once('=') else {
                    continue;
                };
                current_id = id.trim().to_owned();
                value
            }
            _ => {
                // <!ENTITY id "value">
                let Some(rest) = trimmed.strip_prefix("<!ENTITY") else {
                    continue;
                };
                let rest = rest.trim_start();
                let Some((id, value)) = rest.split_once(char::is_whitespace) else {
                    continue;
                };
                current_id = id.to_owned();
                value
            }
        };
        if WORDS.iter().any(|w| contains_word(value, w)) {
            hits.push(Hit {
                file: file.to_owned(),
                line: n + 1,
                id: current_id.clone(),
                text: value.trim().to_owned(),
            });
        }
    }
    hits
}

/// Case-sensitive whole-word match, so "mozilla.org" in a URL is ignored.
fn contains_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let mut after = text[i + word.len()..].chars();
        let next = after.next();
        // A dot before the word, or a dot followed by more name after it,
        // means a host name ("addons.Mozilla.org"), not prose ("Firefox.").
        let before_ok = before.is_none_or(|c| !c.is_alphanumeric() && c != '.');
        let after_ok = match next {
            None => true,
            Some('.') => after.next().is_none_or(|c| !c.is_alphanumeric()),
            Some(c) => !c.is_alphanumeric(),
        };
        before_ok && after_ok
    })
}

pub fn run(dirs: &[PathBuf], allowlist_path: &Path) -> Result<()> {
    let text = fs::read_to_string(allowlist_path)
        .with_context(|| format!("reading {}", allowlist_path.display()))?;
    let allowlist = Allowlist::parse(&text)?;
    let report = audit(dirs, &allowlist)?;
    for hit in &report.hits {
        println!("{}:{}: {}  {}", hit.file, hit.line, hit.id, hit.text);
    }
    for key in &report.unused {
        eprintln!("warning: allowlist entry {key:?} matched nothing (remove it?)");
    }
    eprintln!(
        "{} branded string(s) found, {} allowlist entr(y/ies) used",
        report.hits.len(),
        report.allowed
    );
    ensure!(report.hits.is_empty(), "branding audit failed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FTL: &str = "\
# Firefox in a comment is fine
about-title = About { -brand-short-name }
crash-msg = Firefox crashed.
    .title = Mozilla rocks
url-msg = See https://support.mozilla.org/
multi =
    Something about
    Firefox again
";

    #[test]
    fn finds_ftl_messages_and_attributes() {
        let hits = scan_text("x.ftl", "ftl", FTL);
        let ids: Vec<_> = hits.iter().map(|h| (h.id.as_str(), h.line)).collect();
        assert_eq!(ids, [("crash-msg", 3), ("crash-msg", 4), ("multi", 8)]);
    }

    #[test]
    fn finds_properties_and_dtd() {
        let props = "# Firefox\nkey1=Hello Firefox\nkey2=nothing\n";
        assert_eq!(scan_text("a.properties", "properties", props)[0].id, "key1");
        let dtd = "<!ENTITY brand.label \"Mozilla Firefox\">\n<!ENTITY other \"x\">\n";
        assert_eq!(scan_text("a.dtd", "dtd", dtd)[0].id, "brand.label");
    }

    #[test]
    fn word_boundaries() {
        assert!(contains_word("Firefox crashed", "Firefox"));
        assert!(contains_word("(Mozilla)", "Mozilla"));
        assert!(!contains_word("support.mozilla.org", "Mozilla"));
        assert!(!contains_word("FirefoxView", "Firefox"));
        assert!(!contains_word("addons.Mozilla.org", "Mozilla"));
        assert!(contains_word("Please restart Firefox.", "Firefox"));
        assert!(!contains_word("Firefox.com", "Firefox"));
    }

    #[test]
    fn allowlist_by_id_and_by_file() {
        let list = Allowlist::parse(
            "# comment\ncrash-msg   removed in Phase 2\nother/x.ftl:multi  kept on purpose\n",
        )
        .unwrap();
        let hit = |file: &str, id: &str| Hit {
            file: file.into(),
            line: 1,
            id: id.into(),
            text: String::new(),
        };
        assert!(list.matching_key(&hit("a.ftl", "crash-msg")).is_some());
        assert!(
            list.matching_key(&hit("dir/other/x.ftl", "multi"))
                .is_some()
        );
        assert!(list.matching_key(&hit("dir/x.ftl", "multi")).is_none());
        assert!(Allowlist::parse("no-reason-id\n").is_err());
    }

    #[test]
    fn audit_reports_unallowed_and_unused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.ftl"), FTL).unwrap();
        let list = Allowlist::parse("crash-msg reason\nstale-id reason\n").unwrap();
        let report = audit(&[dir.path().to_path_buf()], &list).unwrap();
        assert_eq!(report.hits.len(), 1);
        assert_eq!(report.hits[0].id, "multi");
        assert_eq!(report.unused, ["stale-id"]);
    }
}
