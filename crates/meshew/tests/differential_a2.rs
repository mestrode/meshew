// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod a2_common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn live_cpp_a2_oracle_matches_golden_and_rust() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let work = std::env::temp_dir().join(format!("meshew-a2-differential-{}", std::process::id()));
    if work.exists() {
        fs::remove_dir_all(&work).expect("clear stale A2 differential work directory");
    }
    fs::create_dir_all(&work).expect("create A2 differential work directory");
    let binary = work.join("number_test");

    // Disable host-specific FMA contraction so the oracle keeps C++ operation order.
    let mut compiler = Command::new("g++");
    compiler
        .arg("-O3")
        .arg("-ffp-contract=off")
        .arg("-std=c++17");
    #[cfg(target_os = "linux")]
    compiler.arg("-static");
    let compile = compiler
        .arg("-I")
        .arg(repo_root.join("vendor/tangle"))
        .arg("-o")
        .arg(&binary)
        .arg(manifest_dir.join("tests/cpp/number_test.cpp"))
        .arg(repo_root.join("vendor/tangle/float256.cpp"))
        .arg("-lm")
        .output()
        .expect("run the live A2 C++ oracle compiler");
    assert!(
        compile.status.success(),
        "A2 C++ oracle compilation failed\n{}\n{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );

    let run = Command::new(&binary)
        .output()
        .expect("run the live A2 C++ oracle");
    assert!(
        run.status.success(),
        "A2 C++ oracle execution failed\n{}",
        String::from_utf8_lossy(&run.stderr)
    );

    let golden_path = manifest_dir.join("tests/golden/a2_vectors.txt");
    let golden = fs::read(&golden_path).expect("read committed A2 golden vectors");
    if run.stdout != golden {
        let offset = run
            .stdout
            .iter()
            .zip(golden.iter())
            .position(|(fresh, committed)| fresh != committed)
            .unwrap_or(run.stdout.len().min(golden.len()));
        panic!(
            "live A2 C++ output differs from the committed golden at byte {offset}: fresh {} bytes, golden {} bytes",
            run.stdout.len(),
            golden.len()
        );
    }

    let fresh = String::from_utf8(run.stdout).expect("A2 oracle output is UTF-8");
    let (integers, formats, parses) = a2_common::assert_rust_matches(&fresh);
    println!(
        "validated {integers} integer, {formats} format, and {parses} parse live differential vectors"
    );
    let _ = fs::remove_dir_all(&work);
}
