// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! File opening helpers transliterated from `tangle.cpp`.
use std::fs::{File, OpenOptions};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use crate::console::{ConsoleSink, LineEvent};

/// Builds a path from UTF-8. Rust paths already use the native wide API on
/// Windows and UTF-8 bytes on POSIX.
pub fn fs_path(path: &str) -> PathBuf {
    PathBuf::from(path)
}

/// Attribute query used by filename-resolution probes.
pub fn file_exists(filename: &str) -> bool {
    std::fs::metadata(fs_path(filename)).is_ok()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenMode {
    Input,
    Output,
}

/// Opens a stream with the C++ bounded lock retry policy. Output mode has the
/// same create/truncate behavior as std::ios::out.
pub fn open_with_retry(
    filename: &str,
    mode: OpenMode,
    must_exist: bool,
    sink: &mut dyn ConsoleSink,
) -> Option<File> {
    let mut delay_ms = 25_u64;
    for attempt in 0..8 {
        let opened = match mode {
            OpenMode::Input => File::open(fs_path(filename)),
            OpenMode::Output => OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(fs_path(filename)),
        };
        if let Ok(file) = opened {
            if attempt > 0 {
                sink.emit(LineEvent::OpenRetrySucceeded { filename });
            }
            return Some(file);
        }
        if must_exist && !file_exists(filename) {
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
