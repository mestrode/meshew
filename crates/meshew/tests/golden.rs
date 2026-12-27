// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod common;

use std::fs;

#[test]
fn committed_oracle_golden_vectors_match_rust() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/a1_vectors.txt");
    let text = fs::read_to_string(path).expect("read committed A1 golden vectors");
    let (arithmetic, predicates) = common::assert_rust_matches(&text);
    println!("validated {arithmetic} arithmetic and {predicates} predicate golden vectors");
}
