#!/bin/sh
# Everything that has to hold before a commit: strict lints and all tests, as on GitHub.
set -eu
cd "$(dirname "$0")/.."
cargo clippy --workspace --locked --profile fast --all-targets -- -D warnings
cargo test --workspace --locked --profile fast
echo "All good."
