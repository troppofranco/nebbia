// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Messages to stderr and, with `--log`, to a file.
//!
//! When Nebbia starts the updater and quits, the pipes it gave it close:
//! writing must never panic (`eprintln!` would), and the file is then the
//! only record of what happened.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static FILE: OnceLock<Mutex<File>> = OnceLock::new();

pub fn to_file(path: &Path) -> std::io::Result<()> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let _ = FILE.set(Mutex::new(file));
    Ok(())
}

pub fn write(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
    if let Some(file) = FILE.get()
        && let Ok(mut file) = file.lock()
    {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or_default();
        let _ = writeln!(file, "[{secs}] {message}");
    }
}

/// Like `eprintln!`, without panicking and also into the log file.
macro_rules! say {
    ($($arg:tt)*) => {
        $crate::log::write(&format!($($arg)*))
    };
}
pub(crate) use say;
