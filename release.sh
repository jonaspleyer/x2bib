#!/usr/bin/env bash
set -euo pipefail

# Base crate first, then crates depending on it. x2bib-app is skipped (deployed via GitHub Pages).
echo "STARTING RELEASE"
cd x2bib
cargo test && cargo test -r && cargo test --all-features && cargo test --all-features -r
echo "BASE CRATE"
cargo publish -n && cargo publish
echo "PYPI"
# maturin publish --features pyo3,openssl_vendored
cd ..

cd x2bib-cli
cargo test && cargo test -r && cargo test --all-features && cargo test --all-features -r
echo "CLI"
cargo publish -n && cargo publish
cd ..

echo "FINISHED RELEASE"
