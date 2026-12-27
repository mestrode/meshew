# Vendored upstream sources

Read-only snapshot of the upstream C++ implementation of `tangle`, the FEMM 5.0
mesher that this crate ports to Rust. Do not edit anything under `vendor/`;
re-vendor from upstream instead and update this file.

## Source

| Path | Upstream | Branch | Commit | Upstream commit date | License |
|------|----------|--------|--------|----------------------|---------|
| `tangle/` | https://github.com/dcm3c/tangle | `master` | `8d6adc341347e023d6cc20e7418e4e98d1ca1da2` | 2026-12-19 16:13:19 -0500 | MIT, (c) 2026 David Meeker |

The copy was vendored on 2026-12-27 (Europe/Berlin) by cloning the upstream
repository at the commit above and was verified byte-identical to the cloned
tree with `diff -r`.

`dcm3c/tangle` is the leading tangle repository. For the record: a second copy
of tangle as vendored inside FEMM-Qt
(https://github.com/dcm3c/femm-qt, `main` @
`7314bf9077b65bee1932a04d924cc545c377f754`, `tangle/` folder) was reviewed and
rejected in favor of this standalone snapshot. Its `tangle.cpp` is version
0.4.28 (03 Dec 2026) and byte-identical to the standalone repository at commit
`d13c95abe276cc7208755f0f1f3418d26fd6a68b` (2026-12-03), so the standalone
snapshot is strictly newer. The files `float256.cpp`, `float256.h` and
`tangle_mesh.h` were byte-identical in both copies.

## tangle/ (standalone repository, version 0.4.30)

Full snapshot of the `dcm3c/tangle` repository root, 47 files:

- `tangle.cpp`: the C++17 mesher, version 0.4.30 (19 Dec 2026).
- `float256.cpp`, `float256.h`: exact-arithmetic core.
- `tangle_mesh.h`: mesh structures and library API.
- `tangle.py`: Python implementation with identical functionality
  (`.poly`/`.node` input only), also version 0.4.30.
- `tangle_c.cpp`, `tangle_c.h`, `tangle_c.md`, `tangle_c_test.c`,
  `test_tangle_c.py`: experimental plain-C API, its documentation and tests.
- `*.poly`, `*.feh`, `*.fee`: test fixtures and FEMM example problems.
- `make_*.py`, `showmesh.py`, `sanity_check.sh`: fixture generators and
  the test harness.
- `LICENSE` (MIT), `README.md`, `polyformat.txt`.

## Copyright and license

All files under `vendor/` are Copyright (c) 2026 David Meeker, licensed under
the MIT License (SPDX identifier: MIT). The upstream license text is retained
at `tangle/LICENSE`; every vendored source file also carries an in-file SPDX
copyright and license header. Copyright and license metadata for this copy is
declared in the repository-root `REUSE.toml` (REUSE specification,
https://reuse.software); compliance is verified with `reuse lint`.
