// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

//! Shared test support for the seam-pin and CLI test binaries (issue #32).
//!
//! Scratch directories with unique names and panic-safe cleanup, argv
//! construction for the in-process CLI seam, output capture with SHA-256,
//! and loading of the seam-pin output manifests. The SHA-256 helper is
//! std-only: ADR 0004 keeps the workspace dependency-free, so the test
//! support carries its own implementation instead of adding a crate
//! dependency.

// Several test binaries include this module and use different subsets of
// the helpers; items unused by a given binary are expected.
#![allow(dead_code)]

pub mod sha256;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Counter that makes scratch directory names unique within one process.
static NEXT_SCRATCH_DIR: AtomicU64 = AtomicU64::new(0);

/// a unique temporary directory that removes itself on drop, including on
/// panic, so tests cannot leave scratch files behind.
pub struct ScratchDir(PathBuf);

impl ScratchDir {
    /// Creates a scratch directory under the system temp dir. The name
    /// combines the label, the process id, and an atomic counter, so
    /// parallel test processes never collide and no fixed names are used.
    pub fn new(label: &str) -> Self {
        let serial = NEXT_SCRATCH_DIR.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("meshew-{label}-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create scratch directory");
        Self(path)
    }

    /// The scratch directory itself.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Absolute path of name inside the scratch directory.
    pub fn join(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().into_owned()
    }

    /// Copies source into the directory as name and returns the absolute
    /// path of the copy.
    pub fn copy_in(&self, source: &Path, name: &str) -> String {
        let dest = self.join(name);
        fs::copy(source, &dest).expect("copy file into scratch directory");
        dest
    }

    /// Names of all entries in the directory (non-recursive, sorted).
    pub fn file_names(&self) -> BTreeSet<String> {
        fs::read_dir(&self.0)
            .expect("read scratch directory")
            .map(|entry| {
                entry
                    .expect("scratch directory entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    /// Captures the files a seam invocation produced: every file except
    /// the named inputs, with name, size, and SHA-256, sorted by name.
    pub fn output_files(&self, inputs: &[&str]) -> Vec<CapturedOutput> {
        let mut outputs = Vec::new();
        for entry in fs::read_dir(&self.0).expect("read scratch directory") {
            let entry = entry.expect("scratch directory entry");
            let name = entry.file_name().to_string_lossy().into_owned();
            if inputs.contains(&name.as_str()) {
                continue;
            }
            assert!(
                entry.file_type().expect("scratch entry type").is_file(),
                "unexpected non-file output: {name}"
            );
            let bytes = fs::read(entry.path()).expect("read produced output");
            outputs.push(CapturedOutput {
                sha256: sha256::sha256_hex(&bytes),
                size: bytes.len() as u64,
                name,
            });
        }
        outputs.sort_by(|a, b| a.name.cmp(&b.name));
        outputs
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One produced output file: relative name, size in bytes, SHA-256 hex.
pub struct CapturedOutput {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// Builds argv for the in-process CLI seam: argv[0] plus the given
/// arguments, exactly like platform_main's process args. tangle_main skips
/// argv[0].
pub fn seam_argv(items: &[&str]) -> Vec<String> {
    std::iter::once("meshew")
        .chain(items.iter().copied())
        .map(str::to_string)
        .collect()
}

/// Repository root, derived from the crate manifest directory.
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// One expected output file from an output manifest.
pub struct ManifestOutput {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// a parsed seam-pin output manifest (issue #32): expected status, exact
/// arguments, fixture source, and the complete sorted output file list
/// with size and SHA-256 per file. Refusal cases carry no outputs.
pub struct OutputManifest {
    pub case_id: String,
    pub fixture: String,
    pub fixture_source: String,
    pub input_name: String,
    pub args: Vec<String>,
    pub expected_status: String,
    pub provenance: String,
    pub outputs: Vec<ManifestOutput>,
}

impl OutputManifest {
    /// Looks up one expected output by name; panics if absent.
    pub fn output(&self, name: &str) -> &ManifestOutput {
        self.outputs
            .iter()
            .find(|output| output.name == name)
            .unwrap_or_else(|| panic!("no output {name} in manifest {}", self.case_id))
    }
}

/// Loads the seam-pin output manifest of one case.
pub fn load_output_manifest(case_id: &str) -> OutputManifest {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/output-manifests/seam-pin")
        .join(format!("{case_id}.manifest"));
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read output manifest {}: {error}", path.display()));
    parse_output_manifest(&text)
}

/// Parses the line-based manifest format: "key: value" header lines and
/// "output: <name> <size> <sha256>" entries. Comments and blank lines are
/// ignored; unknown keys fail the parse.
pub fn parse_output_manifest(text: &str) -> OutputManifest {
    let mut case_id = None;
    let mut fixture = None;
    let mut fixture_source = None;
    let mut input_name = None;
    let mut args = None;
    let mut expected_status = None;
    let mut provenance = None;
    let mut outputs = Vec::new();

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(": ")
            .unwrap_or_else(|| panic!("malformed manifest line: {line}"));
        match key {
            "case_id" => case_id = Some(value.to_string()),
            "fixture" => fixture = Some(value.to_string()),
            "fixture_source" => fixture_source = Some(value.to_string()),
            "input_name" => input_name = Some(value.to_string()),
            "args" => {
                args = Some(
                    value
                        .split_whitespace()
                        .map(str::to_string)
                        .collect::<Vec<_>>(),
                )
            }
            "expected_status" => expected_status = Some(value.to_string()),
            "provenance" => provenance = Some(value.to_string()),
            "output" => {
                let fields: Vec<&str> = value.split_whitespace().collect();
                assert_eq!(
                    fields.len(),
                    3,
                    "malformed output entry (need name, size, sha256): {line}"
                );
                outputs.push(ManifestOutput {
                    name: fields[0].to_string(),
                    size: fields[1]
                        .parse()
                        .unwrap_or_else(|_| panic!("malformed output size: {line}")),
                    sha256: fields[2].to_string(),
                });
            }
            other => panic!("unknown manifest key: {other}"),
        }
    }

    let manifest = OutputManifest {
        case_id: case_id.unwrap_or_else(|| panic!("manifest without case_id")),
        fixture: fixture.unwrap_or_else(|| panic!("manifest without fixture")),
        fixture_source: fixture_source.unwrap_or_else(|| panic!("manifest without fixture_source")),
        input_name: input_name.unwrap_or_else(|| panic!("manifest without input_name")),
        args: args.unwrap_or_else(|| panic!("manifest without args")),
        expected_status: expected_status
            .unwrap_or_else(|| panic!("manifest without expected_status")),
        provenance: provenance.unwrap_or_else(|| panic!("manifest without provenance")),
        outputs,
    };
    for pair in manifest.outputs.windows(2) {
        assert!(
            pair[0].name < pair[1].name,
            "manifest outputs must be sorted by name"
        );
    }
    manifest
}
