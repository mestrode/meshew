#!/bin/sh
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 mestrode
#
# Shared staticlib/native-libs resolver for the windows-smoke job (the C API
# step and the shim step) and for local MinGW builds (docs/compat-femm-qt.md):
# resolves the cargo staticlib artifact (meshew_capi.lib on the windows-gnu
# target, libmeshew_capi.a elsewhere) and the native libraries rustc reported
# via RUSTFLAGS="--print native-static-libs".
#
# Usage: eval "$(sh capi-link-flags.sh <capi-build.log>)"
# Sets statlib and link_libs in the caller's shell.

set -eu

build_log="${1:?usage: capi-link-flags.sh <capi-build.log>}"

statlib=""
for candidate in target/release/meshew_capi.lib target/release/libmeshew_capi.a; do
    if [ -f "$candidate" ]; then statlib="$candidate"; break; fi
done
if [ -z "$statlib" ]; then
    echo "capi-link-flags: no meshew_capi staticlib under target/release" >&2
    exit 1
fi

link_libs=""
for lib in $(sed -n 's/.*native-static-libs: //p' "$build_log"); do
    case "$lib" in
        -*) link_libs="$link_libs $lib" ;;
        *) link_libs="$link_libs -l$lib" ;;
    esac
done

printf "statlib='%s'\n" "$statlib"
printf "link_libs='%s'\n" "$link_libs"
