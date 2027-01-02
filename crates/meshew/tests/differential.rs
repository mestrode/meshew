// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 mestrode

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn live_cpp_oracle_matches_golden_and_rust() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let work = std::env::temp_dir().join(format!("meshew-a1-differential-{}", std::process::id()));
    if work.exists() {
        fs::remove_dir_all(&work).expect("clear stale differential work directory");
    }
    fs::create_dir_all(&work).expect("create differential work directory");
    let binary = work.join("pred_test");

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
        .arg(manifest_dir.join("tests/cpp/pred_test.cpp"))
        .arg(repo_root.join("vendor/tangle/float256.cpp"))
        .arg("-lm")
        .output()
        .expect("run the live C++ oracle compiler");
    assert!(
        compile.status.success(),
        "C++ oracle compilation failed\n{}\n{}",
        String::from_utf8_lossy(&compile.stdout),
        String::from_utf8_lossy(&compile.stderr)
    );

    let run = Command::new(&binary)
        .output()
        .expect("run the live C++ oracle");
    assert!(
        run.status.success(),
        "C++ oracle execution failed\n{}",
        String::from_utf8_lossy(&run.stderr)
    );

    let golden_path = manifest_dir.join("tests/golden/a1_vectors.txt");
    let golden = fs::read(&golden_path).expect("read committed A1 golden vectors");
    if run.stdout != golden {
        let offset = run
            .stdout
            .iter()
            .zip(golden.iter())
            .position(|(fresh, committed)| fresh != committed)
            .unwrap_or(run.stdout.len().min(golden.len()));
        panic!(
            "live C++ output differs from the committed golden at byte {offset}: fresh {} bytes, golden {} bytes",
            run.stdout.len(),
            golden.len()
        );
    }

    let fresh = String::from_utf8(run.stdout).expect("oracle output is UTF-8");
    let (arithmetic, predicates) = common::assert_rust_matches(&fresh);
    println!(
        "validated {arithmetic} arithmetic and {predicates} predicate live differential vectors"
    );
    let _ = fs::remove_dir_all(&work);
}
