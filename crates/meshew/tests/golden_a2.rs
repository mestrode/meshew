// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a2_common;

use std::fs;

#[test]
fn committed_a2_oracle_vectors_match_rust() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/a2_vectors.txt");
    let text = fs::read_to_string(path).expect("read committed A2 golden vectors");
    let (integers, formats, parses) = a2_common::assert_rust_matches(&text);
    println!("validated {integers} integer, {formats} format, and {parses} parse golden vectors");
}
