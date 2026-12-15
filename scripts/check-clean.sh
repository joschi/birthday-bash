#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target/clean-check}
revision=$(git rev-parse --verify --end-of-options "${1:-HEAD}^{tree}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git archive "$revision" | tar -xf - -C "$work"
cd "$work"
npm --prefix web ci --no-audit --no-fund
make check-fast
