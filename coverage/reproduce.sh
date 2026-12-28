#!/usr/bin/env bash
# Coverage baseline reproduction script for meshew
# Usage: bash coverage/reproduce.sh
#
# Canonical reproduction instruction for coverage/baseline.md.
# Produces two separate, valid coverage reports:
#   - coverage/lcov-test.info   (cargo test --workspace via cargo-llvm-cov)
#   - coverage/lcov-parity.info (full parity corpus via llvm-cov on CLI binary)
#
# A combined report is NOT produced: test binaries and the CLI binary have
# different coverage mappings. This is a limitation of the current artifacts,
# not a claim of technical impossibility.
#
# Platform: Linux required (python3, bash). The parity corpus and the
# -C target-cpu=x86-64 instrumentation flag additionally assume an x86-64
# host. Portability beyond Linux x86-64 is not claimed. The llvm-tools path
# is derived from the rustc host triple, so the tool resolution itself works
# on any host for which the pinned toolchain is installed.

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

# Resolve llvm tools from the pinned toolchain sysroot.
# The host triple is derived from rustc -vV (no hardcoded triple).
resolve_llvm_tools() {
    local sysroot host_triple
    sysroot="$(rustup run "${RUST_TOOLCHAIN}" rustc --print sysroot)"
    host_triple="$(rustup run "${RUST_TOOLCHAIN}" rustc -vV | awk '/^host:/ {print $2}')"
    if [[ -z "${host_triple}" ]]; then
        log_error "Could not derive host triple from rustc -vV"
        exit 1
    fi
    local llvm_bin="${sysroot}/lib/rustlib/${host_triple}/bin"
    if [[ ! -x "${llvm_bin}/llvm-profdata" || ! -x "${llvm_bin}/llvm-cov" ]]; then
        log_error "llvm-tools not found in sysroot: ${llvm_bin}"
        log_error "Install with: rustup component add llvm-tools-preview --toolchain ${RUST_TOOLCHAIN}"
        exit 1
    fi
    LLVM_PROFDATA="${llvm_bin}/llvm-profdata"
    LLVM_COV="${llvm_bin}/llvm-cov"
    log_info "Using llvm-tools from: ${llvm_bin} (host triple: ${host_triple})"
}

# Convert LCOV SF: paths from absolute to repository-relative.
# Uses python3 (already required by the parity runner) for exact
# string-prefix replacement; no regex, no sed escaping issues.
lcov_make_relative() {
    local input=$1 output=$2
    python3 - "${PWD}/" "${input}" "${output}" <<'PYEOF'
import sys
root, inp, outp = sys.argv[1], sys.argv[2], sys.argv[3]
prefix = "SF:" + root
with open(inp) as fin, open(outp, "w") as fout:
    for line in fin:
        if line.startswith(prefix):
            line = "SF:" + line[len(prefix):]
        fout.write(line)
PYEOF
}

# Check prerequisites
check_prereqs() {
    log_info "Checking prerequisites..."

    if ! command -v rustup &> /dev/null; then
        log_error "rustup not found. Please install Rust first."
        exit 1
    fi
    if ! command -v python3 &> /dev/null; then
        log_error "python3 not found. It is required for the parity runner and path conversion."
        exit 1
    fi

    # Install pinned toolchain with llvm-tools (does NOT change the default toolchain)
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

    # Use explicit toolchain, never rustup default
    cargo +"${RUST_TOOLCHAIN}" llvm-cov --workspace --release \
        --lcov --output-path coverage/lcov-test-raw.info
    cargo +"${RUST_TOOLCHAIN}" llvm-cov --workspace --release --summary-only

    # Convert to repository-relative paths (cargo llvm-cov exports absolute paths)
    lcov_make_relative coverage/lcov-test-raw.info coverage/lcov-test.info
    rm coverage/lcov-test-raw.info

    log_info "Test coverage LCOV saved to coverage/lcov-test.info"
}

# Run coverage for parity corpus
run_parity_coverage() {
    log_info "Running coverage for parity corpus..."

    # Single temporary base directory (created, not hardcoded)
    local tmp_base cov_target parity_work profdata
    tmp_base="$(mktemp -d)"
    cov_target="${tmp_base}/llvm-cov-parity"
    parity_work="${tmp_base}/parity-cov-work"
    profdata="${tmp_base}/parity-coverage.profdata"

    # Build CLI with coverage instrumentation using the pinned toolchain
    CARGO_TARGET_DIR="${cov_target}" \
    RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64" \
    cargo +"${RUST_TOOLCHAIN}" build --release -p meshew-cli

    # Run parity with the instrumented binary; tee the runner log for the
    # data-driven profile inventory below.
    # Each candidate process writes one .profraw file (%p = PID, unique per process).
    # The oracle (C++ tangle) is NOT instrumented and writes no profile.
    LLVM_PROFILE_FILE="${cov_target}/%m-%p.profraw" \
    python3 tests/parity/run_parity.py \
        --work-dir "${parity_work}" \
        --candidate-binary "${cov_target}/release/meshew" \
        2>&1 | tee "${tmp_base}/parity-run.log"

    # Data-driven profile inventory: compare candidate-process count,
    # profraw-file count, and SIGABRT-ending candidate-run count.
    local candidate_runs profraw_count abort_runs missing
    candidate_runs="$(python3 -c "import json; print(json.load(open('${parity_work}/summary.json'))['invocation_count'] // 2)")"
    profraw_count="$(ls ${cov_target}/*.profraw 2>/dev/null | wc -l)"
    abort_runs="$(grep -c "candidate={.signal.: 6}" "${tmp_base}/parity-run.log" || true)"
    missing=$((candidate_runs - profraw_count))
    log_info "Profile inventory: ${candidate_runs} candidate processes, ${profraw_count} .profraw files, ${abort_runs} SIGABRT-ending candidate runs"
    if [[ ${missing} -gt 0 ]]; then
        log_warn "${missing} candidate executions produced no profile"
        if [[ ${missing} -eq ${abort_runs} ]]; then
            log_warn "Missing count equals the SIGABRT-ending candidate-run count; profiles are not written on abort."
            log_warn "Coverage for those abort paths is NOT measured."
        else
            log_warn "Missing count does NOT equal the SIGABRT-ending count (${abort_runs}); investigate other causes (timeout, crash)."
        fi
    elif [[ ${missing} -lt 0 ]]; then
        log_warn "More profraw files (${profraw_count}) than candidate processes (${candidate_runs}); check for stale files."
    fi

    # Merge profiles
    "${LLVM_PROFDATA}" merge -sparse "${cov_target}"/*.profraw -o "${profdata}"

    # Generate report
    "${LLVM_COV}" report "${cov_target}/release/meshew" -instr-profile="${profdata}"

    # Generate LCOV with absolute paths, then convert to repository-relative
    "${LLVM_COV}" export "${cov_target}/release/meshew" \
        -instr-profile="${profdata}" \
        -format=lcov > coverage/lcov-parity-raw.info
    lcov_make_relative coverage/lcov-parity-raw.info coverage/lcov-parity.info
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
