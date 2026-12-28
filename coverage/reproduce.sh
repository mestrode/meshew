#!/usr/bin/env bash
# Coverage baseline reproduction script for meshew
# Usage: bash coverage/reproduce.sh

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

log_info() { echo -e "${GREEN}[INFO]${NC} $1"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }

# Check prerequisites
check_prereqs() {
    log_info "Checking prerequisites..."
    
    if ! command -v rustup &> /dev/null; then
        log_error "rustup not found. Please install Rust first."
        exit 1
    fi
    
    # Install pinned toolchain with llvm-tools
    log_info "Installing Rust toolchain 1.101.0 with llvm-tools-preview..."
    rustup toolchain install 1.101.0 --profile minimal --component clippy,rustfmt,llvm-tools-preview
    rustup default 1.101.0
    
    # Install cargo-llvm-cov
    if ! command -v cargo-llvm-cov &> /dev/null; then
        log_info "Installing cargo-llvm-cov..."
        cargo install cargo-llvm-cov --locked
    fi
    
    log_info "Prerequisites OK"
}

# Run coverage for cargo test
run_test_coverage() {
    log_info "Running coverage for cargo test --workspace..."
    
    cargo llvm-cov --workspace --release --lcov --output-path coverage/lcov-test.info
    cargo llvm-cov --workspace --release --summary-only
    
    log_info "Test coverage LCOV saved to coverage/lcov-test.info"
}

# Run coverage for parity corpus
run_parity_coverage() {
    log_info "Running coverage for parity corpus..."
    
    # Build CLI with coverage instrumentation
    export CARGO_TARGET_DIR=target/llvm-cov-parity
    export RUSTFLAGS="-C instrument-coverage -C target-cpu=x86-64"
    cargo build --release -p meshew-cli
    
    # Run parity with instrumented binary
    export LLVM_PROFILE_FILE="target/llvm-cov-parity/%m-%p.profraw"
    python3 tests/parity/run_parity.py \
        --work-dir target/parity-cov-work \
        --candidate-binary target/llvm-cov-parity/release/meshew
    
    # Merge profiles
    LLVM_PROFDATA="\$HOME/.rustup/toolchains/1.101.0-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-profdata"
    LLVM_COV="\$HOME/.rustup/toolchains/1.101.0-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/llvm-cov"
    
    $LLVM_PROFDATA merge -sparse target/llvm-cov-parity/*.profraw -o target/parity-coverage.profdata
    
    # Generate report
    $LLVM_COV report target/llvm-cov-parity/release/meshew -instr-profile=target/parity-coverage.profdata
    
    # Generate LCOV
    $LLVM_COV export target/llvm-cov-parity/release/meshew \
        -instr-profile=target/parity-coverage.profdata \
        -format=lcov > coverage/lcov-parity-raw.info
    
    # Convert to relative paths
    sed 's|SF:\$(pwd)/|SF:|g' coverage/lcov-parity-raw.info > coverage/lcov-parity.info
    rm coverage/lcov-parity-raw.info
    
    log_info "Parity coverage LCOV saved to coverage/lcov-parity.info"
}

# Clean up temporary files
cleanup() {
    log_info "Cleaning up temporary files..."
    rm -rf target/llvm-cov-parity
    rm -rf target/parity-cov-work
    rm -f target/parity-coverage.profdata
}

# Main
main() {
    log_info "Starting coverage baseline reproduction..."
    
    check_prereqs
    run_test_coverage
    run_parity_coverage
    cleanup
    
    log_info "Coverage baseline reproduction complete!"
    log_info "Results:"
    log_info "  - Test coverage: coverage/lcov-test.info"
    log_info "  - Parity coverage: coverage/lcov-parity.info"
    log_info ""
    log_warn "Note: A combined coverage report is not available because test binaries"
    log_warn "and the CLI binary have different coverage mappings."
}

main "$@"
