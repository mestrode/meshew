#!/usr/bin/env bash
# Coverage baseline reproduction script for meshew
# Usage: bash coverage/reproduce.sh
#
# Produces two separate, valid coverage reports:
#   - coverage/lcov-test.info   (cargo test --workspace via cargo-llvm-cov)
#   - coverage/lcov-parity.info (full parity corpus via llvm-cov on CLI binary)
#
# A combined report is NOT produced: test binaries and the CLI binary have
# different coverage mappings. This is a limitation of the current artifacts,
# not a claim of technical impossibility.

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

log_info() { echo -e "${GREEN}[INFO]${NC} $1"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }

# Pinned versions
RUST_TOOLCHAIN="1.101.0"
CARGO_LLVM_COV_VERSION="0.9.4"

# Resolve llvm tools from the pinned toolchain sysroot (no hardcoded paths)
resolve_llvm_tools() {
    local sysroot
    sysroot="$(rustup run "${RUST_TOOLCHAIN}" rustc --print sysroot)"
    local llvm_bin="${sysroot}/lib/rustlib/x86_64-unknown-linux-gnu/bin"
    if [[ ! -x "${llvm_bin}/llvm-profdata" || ! -x "${llvm_bin}/llvm-cov" ]]; then
        log_error "llvm-tools not found in sysroot: ${llvm_bin}"
        log_error "Install with: rustup component add llvm-tools-preview --toolchain ${RUST_TOOLCHAIN}"
        exit 1
    fi
    LLVM_PROFDATA="${llvm_bin}/llvm-profdata"
    LLVM_COV="${llvm_bin}/llvm-cov"
    log_info "Using llvm-tools from: ${llvm_bin}"
}

# Check prerequisites
check_prereqs() {
    log_info "Checking prerequisites..."

    if ! command -v rustup &> /dev/null; then
        log_error "rustup not found. Please install Rust first."
        exit 1
    fi

    # Install pinned toolchain with llvm-tools (does NOT change default)
    log_info "Ensuring Rust toolchain ${RUST_TOOLCHAIN} with llvm-tools-preview..."
    rustup toolchain install "${RUST_TOOLCHAIN}" --profile minimal \
        --component clippy,rustfmt,llvm-tools-preview

    # Install pinned cargo-llvm-cov version
    local installed_version
    installed_version="$(cargo llvm-cov --version 2>/dev/null | grep -oP "(?<=cargo-llvm-cov )\d+\.\d+\.\d+" || echo "none")"
    if [[ "${installed_version}" != "${CARGO_LLVM_COV_VERSION}" ]]; then
        log_info "Installing cargo-llvm-cov ${CARGO_LLVM_COV_VERSION}..."
        cargo install cargo-llvm-cov --version "${CARGO_LLVM_COV_VERSION}" --locked
    else
        log_info "cargo-llvm-cov ${CARGO_LLVM_COV_VERSION} already installed"
    fi

    resolve_llvm_tools
    log_info "Prerequisites OK"
}

# Run coverage for cargo test
run_test_coverage() {
    log_info "Running coverage for cargo test --workspace..."

    # Use explicit toolchain, no rustup default
    cargo +"${RUST_TOOLCHAIN}" llvm-cov --workspace --release \
        --lcov --output-path coverage/lcov-test-raw.info
    cargo +"${RUST_TOOLCHAIN}" llvm-cov --workspace --release --summary-only

    # Convert to repository-relative paths (cargo llvm-cov exports absolute paths)
    local repo_root
    repo_root="$(pwd)"
    sed "s|^SF:${repo_root}/|SF:|" coverage/lcov-test-raw.info > coverage/lcov-test.info
    rm coverage/lcov-test-raw.info

    log_info "Test coverage LCOV saved to coverage/lcov-test.info"
}

# Run coverage for parity corpus
run_parity_coverage() {
    log_info "Running coverage for parity corpus..."

    # Use mktemp -d for temporary directories (creates them, no hardcoded paths)
    local tmp_base cov_target parity_work profdata_dir profdata
    tmp_base="$(mktemp -d)"
    cov_target="${tmp_base}/llvm-cov-parity"
    parity_work="${tmp_base}/parity-cov-work"
    profdata_dir="${tmp_base}"
    profdata="${profdata_dir}/parity-coverage.profdata"

    # Build CLI with coverage instrumentation using pinned toolchain
    CARGO_TARGET_DIR="${cov_target}" \
    RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64" \
    cargo +"${RUST_TOOLCHAIN}" build --release -p meshew-cli

    # Run parity with instrumented binary
    # Each candidate process writes one .profraw file (%p = PID, unique per process)
    # Oracle (C++ tangle) is NOT instrumented and writes no profile
    LLVM_PROFILE_FILE="${cov_target}/%m-%p.profraw" \
    python3 tests/parity/run_parity.py \
        --work-dir "${parity_work}" \
        --candidate-binary "${cov_target}/release/meshew"

    # Profile inventory: count candidate processes vs profraw files
    local candidate_runs profraw_count
    candidate_runs="$(python3 -c "import json; print(json.load(open('${parity_work}/summary.json'))['invocation_count'] // 2)")"
    profraw_count="$(ls ${cov_target}/*.profraw 2>/dev/null | wc -l)"
    log_info "Profile inventory: ${candidate_runs} candidate processes, ${profraw_count} .profraw files"
    if [[ ${candidate_runs} -ne ${profraw_count} ]]; then
        log_warn "Missing profiles: $((candidate_runs - profraw_count)) candidate executions produced no profile"
        log_warn "Known cause: 6 CLI error-path cases abort with SIGABRT (signal 6) and do not write profiles."
        log_warn "Coverage for those abort paths is NOT measured."
    fi

    # Merge profiles
    "${LLVM_PROFDATA}" merge -sparse "${cov_target}"/*.profraw -o "${profdata}"

    # Generate report
    "${LLVM_COV}" report "${cov_target}/release/meshew" -instr-profile="${profdata}"

    # Generate LCOV with absolute paths
    "${LLVM_COV}" export "${cov_target}/release/meshew" \
        -instr-profile="${profdata}" \
        -format=lcov > coverage/lcov-parity-raw.info

    # Convert to repository-relative paths.
    # llvm-cov exports SF: lines with the absolute path used at compile time.
    # We strip everything up to and including the repo root.
    local repo_root
    repo_root="$(pwd)"
    sed "s|^SF:${repo_root}/|SF:|" coverage/lcov-parity-raw.info > coverage/lcov-parity.info
    rm coverage/lcov-parity-raw.info

    # Cleanup temporary directory
    rm -rf "${tmp_base}"

    log_info "Parity coverage LCOV saved to coverage/lcov-parity.info"
}

# Main
main() {
    log_info "Starting coverage baseline reproduction..."

    check_prereqs
    run_test_coverage
    run_parity_coverage

    log_info "Coverage baseline reproduction complete!"
    log_info "Results:"
    log_info "  - Test coverage: coverage/lcov-test.info"
    log_info "  - Parity coverage: coverage/lcov-parity.info"
    log_info ""
    log_warn "Note: A combined coverage report is not produced because test binaries"
    log_warn "and the CLI binary have different coverage mappings in the current artifacts."
}

main "$@"
