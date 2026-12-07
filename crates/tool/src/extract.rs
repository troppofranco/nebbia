// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Extraction of the `.tar.xz` source archive.

use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::Path;

use anyhow::{Context, Result, ensure};

/// Extracts `archive` (a `.tar.xz` with a single top-level directory) so that
/// the contents of that directory end up in `dest`. Work happens in
/// `staging`; `dest` only appears once extraction has fully succeeded.
pub fn extract_tar_xz(archive: &Path, staging: &Path, dest: &Path) -> Result<()> {
    let file = File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
    let xz = liblzma::read::XzDecoder::new(BufReader::with_capacity(1 << 20, file));
    extract_single_root(xz, staging, dest)
}

fn extract_single_root(reader: impl Read, staging: &Path, dest: &Path) -> Result<()> {
    ensure!(!dest.exists(), "{} already exists", dest.display());
    if staging.exists() {
        // Left over by an interrupted run; it is ours to remove.
        fs::remove_dir_all(staging)
            .with_context(|| format!("removing stale {}", staging.display()))?;
    }
    fs::create_dir_all(staging)?;

    let mut archive = tar::Archive::new(reader);
    archive.set_preserve_permissions(true);
    archive.set_overwrite(false);
    let mut count: u64 = 0;
    for entry in archive.entries().context("reading archive")? {
        let mut entry = entry.context("reading archive entry")?;
        // `unpack_in` refuses absolute paths, `..` components and writes
        // through symlinks that leave `staging`.
        let inside = entry.unpack_in(staging).with_context(|| {
            format!("extracting {}", entry.path().unwrap_or_default().display())
        })?;
        ensure!(inside, "archive entry escapes the destination directory");
        count += 1;
        if count.is_multiple_of(50_000) {
            eprintln!("  {count} files extracted");
        }
    }
    eprintln!("  {count} entries extracted");

    let roots: Vec<_> = fs::read_dir(staging)?.collect::<Result<_, _>>()?;
    ensure!(
        roots.len() == 1 && roots[0].file_type()?.is_dir(),
        "expected the archive to contain a single top-level directory, found {}",
        roots.len()
    );
    fs::rename(roots[0].path(), dest)
        .with_context(|| format!("moving extracted tree to {}", dest.display()))?;
    fs::remove_dir(staging)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar_with(paths: &[&str]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for path in paths {
            let data = b"x";
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, path, &data[..]).unwrap();
        }
        builder.into_inner().unwrap()
    }

    fn xz(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        liblzma::read::XzEncoder::new(data, 1)
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    #[test]
    fn strips_single_root() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("src.tar.xz");
        fs::write(&archive, xz(&tar_with(&["ff-1/a.txt", "ff-1/sub/b.txt"]))).unwrap();
        let dest = dir.path().join("engine");
        extract_tar_xz(&archive, &dir.path().join("staging"), &dest).unwrap();
        assert!(dest.join("a.txt").is_file());
        assert!(dest.join("sub/b.txt").is_file());
        assert!(!dir.path().join("staging").exists());
    }

    #[test]
    fn rejects_multiple_roots() {
        let dir = tempfile::tempdir().unwrap();
        let data = tar_with(&["one/a.txt", "two/b.txt"]);
        let dest = dir.path().join("engine");
        assert!(extract_single_root(&data[..], &dir.path().join("staging"), &dest).is_err());
        assert!(!dest.exists());
    }

    #[test]
    fn refuses_existing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let data = tar_with(&["ff/a.txt"]);
        let dest = dir.path().join("engine");
        fs::create_dir(&dest).unwrap();
        assert!(extract_single_root(&data[..], &dir.path().join("staging"), &dest).is_err());
    }
}
