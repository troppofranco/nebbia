// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nebbia branding.
//!
//! The repository keeps only vector sources (`branding/*.svg`) and the text
//! files of the branding directory (`branding/nebbia/`). `install` builds
//! `engine/browser/branding/nebbia` from them:
//!
//! 1. copy Firefox's `unofficial` branding as a base, so every file the build
//!    expects exists;
//! 2. overlay `branding/nebbia/`;
//! 3. add the default preferences (`prefs/nebbia.js`) and the bundled
//!    extensions pinned in `addons.json`;
//! 4. copy the logo and wordmark SVGs and render every PNG, `.ico` and
//!    `.icns` from them (the Windows installer images and macOS
//!    `Assets.car` stay generic: docs/platforms.md).
//!
//! No binary file is stored in the repository or in a patch.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use resvg::{tiny_skia, usvg};

use crate::icons;

/// Branding directory inside the Firefox source tree.
pub const ENGINE_BRANDING_DIR: &str = "browser/branding/nebbia";
const ENGINE_BASE_DIR: &str = "browser/branding/unofficial";
/// Overlay tree inside the repository's `branding/` directory.
const OVERLAY_DIR: &str = "nebbia";

/// A PNG rendered from an SVG source, fitted and centred in `w`×`h`.
struct Png {
    src: &'static str,
    dest: &'static str,
    w: u32,
    h: u32,
}

const fn png(src: &'static str, dest: &'static str, w: u32, h: u32) -> Png {
    Png { src, dest, w, h }
}

/// Sizes match the files of Firefox's own branding directories.
const PNGS: &[Png] = &[
    // Linux window and desktop icons.
    png("logo.svg", "default16.png", 16, 16),
    png("logo.svg", "default22.png", 22, 22),
    png("logo.svg", "default24.png", 24, 24),
    png("logo.svg", "default32.png", 32, 32),
    png("logo.svg", "default48.png", 48, 48),
    png("logo.svg", "default64.png", 64, 64),
    png("logo.svg", "default128.png", 128, 128),
    png("logo.svg", "default256.png", 256, 256),
    // About dialog, new tab, private browsing.
    png("logo.svg", "content/about-logo.png", 192, 192),
    png("logo.svg", "content/about-logo@2x.png", 384, 384),
    png(
        "logo-private.svg",
        "content/about-logo-private.png",
        192,
        192,
    ),
    png(
        "logo-private.svg",
        "content/about-logo-private@2x.png",
        384,
        384,
    ),
    png("logo.svg", "content/about.png", 300, 236),
    // Windows Start menu tiles.
    png("logo.svg", "VisualElements_70.png", 142, 142),
    png("logo.svg", "VisualElements_150.png", 300, 300),
    png("logo-private.svg", "PrivateBrowsing_70.png", 142, 142),
    png("logo-private.svg", "PrivateBrowsing_150.png", 300, 300),
];

/// Windows and macOS icons, replacing the generic ones of the base
/// branding (pbmode.ico shows Firefox's private-browsing mask). The other
/// .ico files there (new tab, new window, PDF) are generic glyphs.
enum Icon {
    Ico(&'static [u32]),
    Icns,
}

const ICONS: &[(&str, &str, Icon)] = &[
    ("logo.svg", "firefox.ico", Icon::Ico(&[16, 32, 48, 256])),
    ("logo.svg", "firefox64.ico", Icon::Ico(&[16, 32, 48, 64])),
    (
        "logo-private.svg",
        "pbmode.ico",
        Icon::Ico(&[16, 32, 48, 256]),
    ),
    ("logo.svg", "document.ico", Icon::Ico(&[16, 32, 48, 256])),
    ("logo.svg", "firefox.icns", Icon::Icns),
    ("logo.svg", "document.icns", Icon::Icns),
    ("logo.svg", "disk.icns", Icon::Icns),
];

fn render_icon(svg: &[u8], icon: &Icon) -> Result<Vec<u8>> {
    match icon {
        Icon::Ico(sizes) => icons::ico(svg, sizes),
        Icon::Icns => icons::icns(svg),
    }
}

/// SVG sources copied as they are.
const SVGS: &[(&str, &str)] = &[
    ("logo.svg", "content/about-logo.svg"),
    ("wordmark.svg", "content/about-wordmark.svg"),
    // Gecko looks the wordmark up under this file name.
    ("wordmark.svg", "content/firefox-wordmark.svg"),
];

/// Default preferences, installed under a name that sorts before
/// firefox.js (see the comment at the top of prefs/nebbia.js).
const PREFS_DEST: &str = "pref/000-nebbia.js";
/// Directory, relative to the branding directory, of the bundled XPIs.
const ADDONS_DEST: &str = "distribution/extensions";

/// What goes into the generated branding directory besides `branding/`.
pub struct Extras<'a> {
    /// `prefs/nebbia.js`.
    pub prefs: &'a Path,
    /// Bundled extensions: file name in `distribution/extensions/` and
    /// verified XPI to copy.
    pub addons: &'a [(String, PathBuf)],
}

/// Builds `engine/browser/branding/nebbia` from `src` (the repository's
/// `branding/` directory) and `extras`.
pub fn install(src: &Path, extras: &Extras, engine: &Path) -> Result<()> {
    let dest = engine.join(ENGINE_BRANDING_DIR);
    ensure!(
        !dest.exists(),
        "{} already exists: engine/ is not at the upstream base",
        dest.display()
    );
    copy_tree(&engine.join(ENGINE_BASE_DIR), &dest)?;
    copy_tree(&src.join(OVERLAY_DIR), &dest)?;
    fs::copy(extras.prefs, dest.join(PREFS_DEST))
        .with_context(|| format!("copying {}", extras.prefs.display()))?;
    install_addons(extras.addons, &dest)?;
    for (from, to) in SVGS {
        fs::copy(src.join(from), dest.join(to))
            .with_context(|| format!("copying {from} to {to}"))?;
    }
    for p in PNGS {
        let svg = fs::read(src.join(p.src)).with_context(|| format!("reading {}", p.src))?;
        let data = render_png(&svg, p.w, p.h).with_context(|| format!("rendering {}", p.dest))?;
        fs::write(dest.join(p.dest), data).with_context(|| format!("writing {}", p.dest))?;
    }
    for (from, to, icon) in ICONS {
        let target = dest.join(to);
        ensure!(
            target.is_file(),
            "{to} is not in the base branding any more: check ICONS"
        );
        let svg = fs::read(src.join(from)).with_context(|| format!("reading {from}"))?;
        let data = render_icon(&svg, icon).with_context(|| format!("rendering {to}"))?;
        fs::write(&target, data).with_context(|| format!("writing {to}"))?;
    }
    Ok(())
}

/// Copies the XPIs and writes `addons.mozbuild`, which the branding
/// moz.build includes, so the build installs them in `dist/bin/distribution/
/// extensions` (the GRE directory's `distribution`, where Gecko looks for
/// them: `XRE_APP_DISTRIBUTION_DIR` in toolkit/xre/nsXREDirProvider.cpp).
fn install_addons(addons: &[(String, PathBuf)], dest: &Path) -> Result<()> {
    let mut mozbuild = String::from(
        "# This Source Code Form is subject to the terms of the Mozilla Public\n\
         # License, v. 2.0. If a copy of the MPL was not distributed with this\n\
         # file, You can obtain one at https://mozilla.org/MPL/2.0/.\n\n\
         # Generated by `nb-tool apply` from addons.json.\n",
    );
    if !addons.is_empty() {
        fs::create_dir_all(dest.join(ADDONS_DEST))?;
        // FINAL_TARGET is dist/bin/browser (DIST_SUBDIR): ".." is dist/bin.
        mozbuild.push_str("FINAL_TARGET_FILES[\"..\"].distribution.extensions += [\n");
        for (name, path) in addons {
            ensure!(
                !name.contains(['/', '"', '\\']) && name.ends_with(".xpi"),
                "unexpected extension file name {name:?}"
            );
            fs::copy(path, dest.join(ADDONS_DEST).join(name))
                .with_context(|| format!("copying {}", path.display()))?;
            mozbuild.push_str(&format!("    \"{ADDONS_DEST}/{name}\",\n"));
        }
        mozbuild.push_str("]\n");
    }
    fs::write(dest.join("addons.mozbuild"), mozbuild)?;
    Ok(())
}

/// Renders only the PNGs into `out` (flat), to review them without engine/.
pub fn preview(src: &Path, out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    for p in PNGS {
        let svg = fs::read(src.join(p.src)).with_context(|| format!("reading {}", p.src))?;
        let name = p.dest.replace('/', "_");
        fs::write(out.join(&name), render_png(&svg, p.w, p.h)?)?;
        println!("{}", out.join(name).display());
    }
    for (from, to, icon) in ICONS {
        let svg = fs::read(src.join(from)).with_context(|| format!("reading {from}"))?;
        fs::write(out.join(to), render_icon(&svg, icon)?)?;
        println!("{}", out.join(to).display());
    }
    Ok(())
}

/// Recursively copies regular files from `from` into `to`, overwriting.
fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)
                .with_context(|| format!("copying {}", entry.path().display()))?;
        } else {
            bail!("unexpected non-regular file {}", entry.path().display());
        }
    }
    Ok(())
}

/// Renders `svg` fitted and centred in a transparent `w`×`h` PNG. Sources
/// must not contain text, so the output never depends on installed fonts.
pub(crate) fn render_png(svg: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .context("parsing SVG")?;
    let size = tree.size();
    let scale = (w as f32 / size.width()).min(h as f32 / size.height());
    let tx = (w as f32 - size.width() * scale) / 2.0;
    let ty = (h as f32 - size.height() * scale) / 2.0;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).context("invalid PNG size")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, tx, ty),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().context("encoding PNG")
}

/// Converts the text of `input` to paths using only `font` (so the result
/// does not depend on the fonts installed), crops the canvas to the drawing
/// and paints it with `context-fill`, as Gecko's wordmarks expect.
pub fn outline(input: &Path, font: &Path, output: &Path) -> Result<()> {
    let mut db = usvg::fontdb::Database::new();
    db.load_font_file(font)
        .with_context(|| format!("loading font {}", font.display()))?;
    ensure!(!db.is_empty(), "no font face found in {}", font.display());
    let resolver = usvg::FontdbResolver::new(move || db);
    let resolvers = usvg::Resolvers {
        font: &resolver,
        ..usvg::Resolvers::default()
    };
    let svg = fs::read(input).with_context(|| format!("reading {}", input.display()))?;
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default(), &resolvers)
        .context("parsing SVG")?;
    let written = tree.to_string(&usvg::WriteOptions::default());
    // Measure the outlined paths, not the text: a text box follows the
    // font's line metrics, paths follow the ink.
    let outlined = usvg::Tree::from_str(
        &written,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .context("re-parsing outlined SVG")?;
    let bbox = outlined
        .root()
        .abs_bounding_box()
        .filter(|b| b.width() > 0.0)
        .with_context(|| {
            format!(
                "nothing was drawn: is the font family in the SVG the one in {}?",
                font.display()
            )
        })?;

    let start = written.find('>').context("unexpected writer output")? + 1;
    let end = written
        .rfind("</svg>")
        .context("unexpected writer output")?;
    let body = written[start..end].replace("fill=\"#000000\"", "fill=\"context-fill\"");
    let header = "<!-- This Source Code Form is subject to the terms of the Mozilla Public\n   \
                  - License, v. 2.0. If a copy of the MPL was not distributed with this\n   \
                  - file, You can obtain one at https://mozilla.org/MPL/2.0/. -->\n\
                  <!-- Generated by `nb-tool branding outline`: edit the source, not this file. -->\n";
    let out = format!(
        "{header}<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.2} {:.2} {:.2} {:.2}\">{body}</svg>\n",
        bbox.x(),
        bbox.y(),
        bbox.width(),
        bbox.height()
    );
    fs::write(output, out).with_context(|| format!("writing {}", output.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SQUARE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#ff0000"/></svg>"##;

    #[test]
    fn renders_fitted_and_centred() {
        let png = render_png(SQUARE.as_bytes(), 20, 10).unwrap();
        let pixmap = tiny_skia::Pixmap::decode_png(&png).unwrap();
        assert_eq!((pixmap.width(), pixmap.height()), (20, 10));
        // A 10×10 square fitted in 20×10 sits in the middle: transparent at
        // the edges, red at the centre.
        assert_eq!(pixmap.pixel(0, 5).unwrap().alpha(), 0);
        assert_eq!(pixmap.pixel(10, 5).unwrap().red(), 255);
        assert_eq!(pixmap.pixel(19, 5).unwrap().alpha(), 0);
    }

    #[test]
    fn install_overlays_on_base() {
        let dir = tempfile::tempdir().unwrap();
        let engine = dir.path().join("engine");
        let base = engine.join(ENGINE_BASE_DIR);
        fs::create_dir_all(base.join("content")).unwrap();
        fs::create_dir_all(base.join("pref")).unwrap();
        fs::write(base.join("configure.sh"), "MOZ_APP_DISPLAYNAME=Nightly\n").unwrap();
        fs::write(base.join("newtab.ico"), "ico").unwrap();
        for (_, name, _) in ICONS {
            fs::write(base.join(name), "generic").unwrap();
        }

        let src = dir.path().join("branding");
        fs::create_dir_all(src.join("nebbia")).unwrap();
        fs::write(
            src.join("nebbia/configure.sh"),
            "MOZ_APP_DISPLAYNAME=Nebbia\n",
        )
        .unwrap();
        for svg in ["logo.svg", "logo-private.svg", "wordmark.svg"] {
            fs::write(src.join(svg), SQUARE).unwrap();
        }

        let prefs = dir.path().join("nebbia.js");
        fs::write(&prefs, "pref(\"a\", 1);\n").unwrap();
        let xpi = dir.path().join("cached.xpi");
        fs::write(&xpi, "xpi").unwrap();
        let addons = [("a@b.xpi".to_owned(), xpi)];
        let extras = Extras {
            prefs: &prefs,
            addons: &addons,
        };
        install(&src, &extras, &engine).unwrap();
        let dest = engine.join(ENGINE_BRANDING_DIR);
        assert!(dest.join(PREFS_DEST).is_file());
        assert!(dest.join("distribution/extensions/a@b.xpi").is_file());
        let mozbuild = fs::read_to_string(dest.join("addons.mozbuild")).unwrap();
        assert!(mozbuild.contains("\"distribution/extensions/a@b.xpi\","));
        assert_eq!(
            fs::read_to_string(dest.join("configure.sh")).unwrap(),
            "MOZ_APP_DISPLAYNAME=Nebbia\n"
        );
        assert!(dest.join("newtab.ico").is_file(), "base files are kept");
        assert_eq!(
            &fs::read(dest.join("pbmode.ico")).unwrap()[..4],
            [0, 0, 1, 0]
        );
        assert_eq!(&fs::read(dest.join("disk.icns")).unwrap()[..4], b"icns");
        assert!(dest.join("default256.png").is_file());
        assert!(dest.join("content/about-logo@2x.png").is_file());
        assert!(dest.join("content/firefox-wordmark.svg").is_file());
        // A second install on top is refused.
        assert!(install(&src, &extras, &engine).is_err());
    }
}
