#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

export BIRTHDAY_BASH_POSE_MODEL=$PWD/tests/fixtures/pose/contract.onnx
scripts/package-release.sh "$work/first"
scripts/package-release.sh "$work/second"

set -- "$work/first/"birthday-bash-*.tar.gz
if [[ $# != 1 || ! -f $1 ]]; then
    printf 'Expected one release archive from the first build.\n' >&2
    exit 1
fi
first=$1
second="$work/second/$(basename "$first")"
if ! cmp -s "$first" "$second"; then
    printf 'The release archives differ.\n' >&2
    shasum -a 256 "$first" "$second" >&2
    exit 1
fi
shasum -a 256 "$second"
scripts/check-release.sh "$second" tests/fixtures/pose/non-humanoid.png
