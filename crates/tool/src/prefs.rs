// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `nb-tool check-prefs`: checks that every preference set in
//! `prefs/nebbia.js` exists in the Firefox source.
//!
//! A pref that Firefox renamed or removed is silently ignored by Gecko, so
//! without this check a rebase could quietly turn a privacy setting off.
//! A name is found when:
//! - `firefox.js` or `all.js` declares it (`pref("name"`, `sticky_pref("name"`),
//! - or `StaticPrefList.yaml` has `- name: name`,
//! - or the line carries `// defined-in: <path> ["key"]` and that file
//!   contains `"key"` (by default `"name"`): for prefs that only code reads.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};

const DECLARING_FILES: &[&str] = &[
    "browser/app/profile/firefox.js",
    "modules/libpref/init/all.js",
];
const STATIC_PREFS: &str = "modules/libpref/init/StaticPrefList.yaml";

#[derive(Debug, PartialEq, Eq)]
pub struct Pref {
    pub line: usize,
    pub name: String,
    /// `(path relative to engine/, quoted key to look for)`.
    pub defined_in: Option<(String, String)>,
}

/// Parses a default preferences file. Every line must be blank, a comment
/// or a single `pref("name", value);` or `sticky_pref("name", value);`.
/// A sticky pref keeps a user value even when it equals the default.
pub fn parse(text: &str) -> Result<Vec<Pref>> {
    let mut prefs = Vec::new();
    let mut seen = HashSet::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let n = n + 1;
        if line.is_empty()
            || line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('*')
        {
            continue;
        }
        let Some(rest) = line
            .strip_prefix("pref(\"")
            .or_else(|| line.strip_prefix("sticky_pref(\""))
        else {
            bail!("line {n}: expected `pref(\"name\", value);`, found {line:?}");
        };
        let (name, rest) = rest
            .split_once('"')
            .with_context(|| format!("line {n}: unterminated pref name"))?;
        ensure!(
            !name.is_empty() && !name.contains(char::is_whitespace),
            "line {n}: invalid pref name {name:?}"
        );
        let (code, comment) = split_comment(rest);
        ensure!(
            code.starts_with(',') && code.ends_with(");"),
            "line {n}: expected `pref(\"{name}\", value);`"
        );
        ensure!(
            seen.insert(name.to_owned()),
            "line {n}: {name} is set twice"
        );
        let defined_in = match comment.and_then(|c| c.strip_prefix("defined-in:")) {
            Some(spec) => {
                Some(parse_defined_in(spec.trim(), name).with_context(|| format!("line {n}"))?)
            }
            None => None,
        };
        prefs.push(Pref {
            line: n,
            name: name.to_owned(),
            defined_in,
        });
    }
    Ok(prefs)
}

/// Splits a line at the first `//` that is not inside a string literal.
fn split_comment(line: &str) -> (&str, Option<&str>) {
    let mut in_string = false;
    let mut escaped = false;
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        match bytes[i] {
            _ if escaped => escaped = false,
            b'\\' if in_string => escaped = true,
            b'"' => in_string = !in_string,
            b'/' if !in_string && bytes.get(i + 1) == Some(&b'/') => {
                return (line[..i].trim(), Some(line[i + 2..].trim()));
            }
            _ => {}
        }
    }
    (line.trim(), None)
}

fn parse_defined_in(spec: &str, name: &str) -> Result<(String, String)> {
    let (path, key) = match spec.split_once(char::is_whitespace) {
        Some((path, key)) => {
            let key = key.trim();
            let key = key
                .strip_prefix('"')
                .and_then(|k| k.strip_suffix('"'))
                .with_context(|| format!("defined-in key must be quoted, found {key:?}"))?;
            (path, key)
        }
        None => (spec, name),
    };
    ensure!(
        !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|c| c == ".."),
        "defined-in path must be relative to engine/, found {path:?}"
    );
    Ok((path.to_owned(), key.to_owned()))
}

/// Returns the prefs that the source tree at `engine` does not know.
pub fn missing<'a>(prefs: &'a [Pref], engine: &Path) -> Result<Vec<&'a Pref>> {
    let read = |rel: &str| {
        fs::read_to_string(engine.join(rel)).with_context(|| format!("reading engine/{rel}"))
    };
    let declared: Vec<String> = DECLARING_FILES
        .iter()
        .map(|f| read(f))
        .collect::<Result<_>>()?;
    let static_names: HashSet<String> = read(STATIC_PREFS)?
        .lines()
        .filter_map(|l| l.strip_prefix("- name: "))
        .map(|n| n.trim().to_owned())
        .collect();

    let mut out = Vec::new();
    for pref in prefs {
        let found = match &pref.defined_in {
            Some((path, key)) => read(path)?.contains(&format!("\"{key}\"")),
            None => {
                let quoted = format!("pref(\"{}\"", pref.name);
                static_names.contains(&pref.name) || declared.iter().any(|t| t.contains(&quoted))
            }
        };
        if !found {
            out.push(pref);
        }
    }
    Ok(out)
}

pub fn run(file: &Path, engine: &Path) -> Result<()> {
    ensure!(
        engine.join(STATIC_PREFS).is_file(),
        "{} has no Firefox source: run `nb-tool fetch`",
        engine.display()
    );
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let prefs = parse(&text).with_context(|| file.display().to_string())?;
    let missing = missing(&prefs, engine)?;
    for pref in &missing {
        match &pref.defined_in {
            Some((path, key)) => println!(
                "{}:{}: {}: \"{key}\" not found in engine/{path}",
                file.display(),
                pref.line,
                pref.name
            ),
            None => println!(
                "{}:{}: {}: not declared in firefox.js, all.js or StaticPrefList.yaml",
                file.display(),
                pref.line,
                pref.name
            ),
        }
    }
    eprintln!("{} pref(s) checked, {} unknown", prefs.len(), missing.len());
    ensure!(
        missing.is_empty(),
        "unknown prefs: renamed or removed upstream?"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREFS: &str = r#"/* header
 * more */
// comment
pref("a.b", false);
pref("c.d", "x"); // why
pref("as.showX", true); // defined-in: browser/as.mjs "showX"
pref("e.f", 1); // defined-in: toolkit/e.mjs
sticky_pref("g.h", "s");
pref("i.j", "{\"u\":\"https://x\"}"); // defined-in: toolkit/i.mjs
"#;

    #[test]
    fn parses_prefs_and_annotations() {
        let prefs = parse(PREFS).unwrap();
        let names: Vec<_> = prefs.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a.b", "c.d", "as.showX", "e.f", "g.h", "i.j"]);
        assert_eq!(prefs[1].defined_in, None);
        assert_eq!(
            prefs[2].defined_in,
            Some(("browser/as.mjs".into(), "showX".into()))
        );
        assert_eq!(
            prefs[3].defined_in,
            Some(("toolkit/e.mjs".into(), "e.f".into()))
        );
        assert_eq!(
            prefs[5].defined_in,
            Some(("toolkit/i.mjs".into(), "i.j".into()))
        );
    }

    #[test]
    fn rejects_other_statements() {
        assert!(parse("lockPref(\"a\", 1);\n").is_err());
        assert!(parse("user_pref(\"a\", 1);\n").is_err());
        assert!(parse("pref(\"a\", 1)\n").is_err());
        assert!(parse("pref(\"a\", 1);\npref(\"a\", 2);\n").is_err());
        assert!(parse("pref(\"a\", 1); // defined-in: ../x\n").is_err());
        assert!(parse("pref(\"a\", 1); // defined-in: x showX\n").is_err());
    }

    #[test]
    fn finds_declared_static_and_annotated_prefs() {
        let dir = tempfile::tempdir().unwrap();
        let e = dir.path();
        let write = |rel: &str, text: &str| {
            let p = e.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        };
        write(DECLARING_FILES[0], "pref(\"a.b\", true);\n");
        write(DECLARING_FILES[1], "  sticky_pref(\"g.h\", \"t\");\n");
        write(STATIC_PREFS, "- name: c.d\n  type: bool\n");
        write("browser/as.mjs", "[\"showX\", {}]\n");
        write("toolkit/e.mjs", "const P = \"nope\";\n");
        write("toolkit/i.mjs", "get(\"i.j\")\n");
        let prefs = parse(PREFS).unwrap();
        let missing: Vec<_> = missing(&prefs, e)
            .unwrap()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        assert_eq!(missing, ["e.f"]);
    }
}
