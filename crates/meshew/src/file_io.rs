// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! File opening helpers transliterated from `tangle.cpp`.

#![allow(non_snake_case)]

use std::fs::File;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

/// Builds a path from UTF-8. Rust paths already use the native wide API on
/// Windows and UTF-8 bytes on POSIX.
pub fn fsPath(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// Attribute query used by filename-resolution probes.
pub fn fileExists(filename: &str) -> bool {
    std::fs::metadata(fsPath(filename)).is_ok()
}

/// Opens a read-only stream with the C++ reader's bounded lock retry policy.
pub fn openWithRetry(filename: &str, mustExist: bool) -> Option<File> {
    let mut delay_ms = 25_u64;
    for attempt in 0..8 {
        if let Ok(file) = File::open(fsPath(filename)) {
            if attempt > 0 {
                eprintln!("note: '{filename}' was locked; open succeeded on retry");
            }
            return Some(file);
        }
        if mustExist && !fileExists(filename) {
            return None;
        }
        if attempt >= 7 {
            return None;
        }
        sleep(Duration::from_millis(delay_ms));
        delay_ms = (delay_ms * 2).min(400);
    }
    None
}
