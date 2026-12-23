#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
root=$PWD
model=${BIRTHDAY_BASH_POSE_MODEL:-assets/drawn_humanoid_pose.onnx}
if [[ ! -s "$model" ]]; then
    printf 'Cannot read pose model at %s. See scripts/pose/README.md.\n' "$model" >&2
    exit 1
fi

version=1.31.0
case "$(uname -s):$(uname -m)" in
    Darwin:arm64)
        platform=macos-arm64
        target=aarch64-apple-darwin
        runtime=onnxruntime-osx-arm64-$version
        digest=1031b36dd3bdaa8d976a6130d9cf2a05e9be320b93ae804f8427b91dc3432afc
        rpath='@loader_path'
        tar_owner=(--uid 0 --gid 0 --uname root --gname root)
        ;;
    Linux:x86_64)
        platform=linux-x86_64
        target=x86_64-unknown-linux-gnu
        runtime=onnxruntime-linux-x64-$version
        digest=cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57
        rpath=\$ORIGIN
        tar_owner=(--owner=root:0 --group=root:0)
        ;;
    *) printf 'Build on macOS arm64 or Linux x86_64.\n' >&2; exit 1 ;;
esac

out=${1:-$root/target/dist}
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d "$out/.package.XXXXXXXX")
download=
trap 'rm -rf "$work"; if [[ -n "$download" ]]; then rm -f "$download"; fi' EXIT
cache=$root/target/release-cache
runtime_archive=${BIRTHDAY_BASH_ORT_ARCHIVE:-$cache/$runtime.tgz}
verify_archive() {
    printf '%s  %s\n' "$digest" "$1" | shasum -a 256 -c
}
if [[ -n ${BIRTHDAY_BASH_ORT_ARCHIVE:-} ]]; then
    verify_archive "$runtime_archive"
elif ! verify_archive "$runtime_archive" 2>/dev/null; then
    mkdir -p "$cache"
    download=$(mktemp "$cache/.download.XXXXXXXX")
    curl -fsSL --retry 2 -o "$download" \
        "https://github.com/microsoft/onnxruntime/releases/download/v$version/$runtime.tgz"
    verify_archive "$download"
    mv "$download" "$runtime_archive"
    download=
fi
tar -xzf "$runtime_archive" -C "$work"

npm --prefix web ci --no-audit --no-fund
npm --prefix web run build
build=${CARGO_TARGET_DIR:-$root/target/release-bundle}
ORT_LIB_PATH="$work/$runtime/lib" ORT_PREFER_DYNAMIC_LINK=1 \
    cargo rustc --release --locked --target "$target" --target-dir "$build" \
    --bin birthday-bash -- -C "link-arg=-Wl,-rpath,$rpath"

name=birthday-bash-$platform
bundle=$work/$name
mkdir -p "$bundle/assets" "$bundle/licenses"
cp "$build/$target/release/birthday-bash" "$bundle/"
if [[ $platform == macos-arm64 ]]; then
    versioned_library=libonnxruntime.$version.dylib
    cp "$work/$runtime/lib/$versioned_library" "$bundle/"
    ln -s "$versioned_library" "$bundle/libonnxruntime.dylib"
    cp -P "$work/$runtime/lib/libonnxruntime.1.dylib" "$bundle/"
else
    cp -P "$work/$runtime/lib/"libonnxruntime*.so* "$bundle/"
fi
cp "$work/$runtime/"{LICENSE,ThirdPartyNotices.txt} "$bundle/licenses/"
for asset in README.md backdrops motion music props; do
    cp -R "assets/$asset" "$bundle/assets/"
done
cp "$model" "$bundle/assets/drawn_humanoid_pose.onnx"
cp LICENSE.txt "$bundle/"
cp docs/release.md "$bundle/README.md"

source_name=birthday-bash-source
source_dir=$work/$source_name
mkdir -p "$source_dir/scripts/pose" "$source_dir/web"
cp -R LICENSE.txt README.md Cargo.toml Cargo.lock Makefile build.rs GLOSSARY.md \
    src tests docs "$bundle/assets" "$source_dir/"
cp scripts/*.sh "$source_dir/scripts/"
cp scripts/pose/*.{md,py,txt} "$source_dir/scripts/pose/"
cp -R web/index.html web/*.{json,ts} web/scripts web/src web/tests "$source_dir/web/"

archive_directory() (
    cd "$work"
    local directory=$1
    shift
    # Use stable order, permissions, ownership, and timestamps.
    find "$directory" -name .DS_Store -delete
    find "$directory" -type d -exec chmod 755 {} +
    find "$directory" -type f -exec chmod 644 {} +
    chmod 755 "$@"
    TZ=UTC find "$directory" -exec touch -h -t 200001010000 {} +
    export COPYFILE_DISABLE=1
    find "$directory" -print | LC_ALL=C sort | \
        tar -c --format ustar --no-recursion "${tar_owner[@]}" -f "$directory.tar" -T -
    gzip -n "$directory.tar"
)

archive_directory "$source_name" "$source_dir"/scripts/*.sh
mv "$work/$source_name.tar.gz" "$bundle/assets/"
archive_directory "$name" "$name/birthday-bash"
mv "$work/$name.tar.gz" "$out/"
printf '%s/%s.tar.gz\n' "$out" "$name"
