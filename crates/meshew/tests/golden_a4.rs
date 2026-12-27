// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a3_common;
mod a4_common;

use a3_common::repo_root;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn render(case: &str, stage: &str, path: &Path, overrides: &[&str]) -> String {
    match stage {
        "delaunay" => a4_common::render_delaunay(case, path),
        "clean" => a4_common::render_clean(case, path, overrides),
        "constraints" => a4_common::render_constraints(case, path, overrides),
        "regions" => a4_common::render_regions(case, path, overrides),
        "pbc" => a4_common::render_pbc(case, path, overrides),
        "refine" => a4_common::render_refine(case, path, overrides),
        "edges" => a4_common::render_edges(case, path, overrides),
        "insertion" => a4_common::render_insertion(case, path, overrides),
        "metric" => a4_common::render_metric(case, path, overrides),
        "pipeline" => a4_common::render_pipeline(case, path, overrides),
        other => panic!("unsupported A4 golden stage: {other}"),
    }
}

#[test]
fn committed_a4_cpp_dumps_match_rust() {
    let root = repo_root();
    let golden_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/a4");
    let manifest = fs::read_to_string(golden_dir.join("manifest.tsv"))
        .expect("read committed A4 golden manifest");
    let mut names = BTreeSet::new();
    let mut validated = 0;

    for (index, line) in manifest.lines().enumerate().skip(1) {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 4, "malformed manifest line {}", index + 1);
        let (name, stage, fixture, override_field) = (fields[0], fields[1], fields[2], fields[3]);
        assert!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
            "invalid A4 golden name: {name}"
        );
        assert!(names.insert(name), "duplicate A4 golden name: {name}");
        let owned_overrides: Vec<String> = if override_field == "-" {
            Vec::new()
        } else {
            override_field.split(',').map(str::to_owned).collect()
        };
        let overrides: Vec<&str> = owned_overrides.iter().map(String::as_str).collect();
        let actual = render(name, stage, &root.join(fixture), &overrides);
        let expected = fs::read_to_string(golden_dir.join(format!("{name}.txt")))
            .unwrap_or_else(|error| panic!("read A4 golden {name}: {error}"));
        a4_common::assert_dump(name, &expected, &actual);
        validated += 1;
    }

    let dump_count = fs::read_dir(&golden_dir)
        .expect("read A4 golden directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|value| value.to_str()) == Some("txt"))
        .count();
    assert_eq!(validated, 36, "unexpected A4 manifest case count");
    assert_eq!(dump_count, validated, "unlisted A4 golden dump");
    println!("validated {validated} committed A4 C++ stage and pipeline dumps");
}
