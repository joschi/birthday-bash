#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
root=$PWD
model=${BIRTHDAY_BASH_POSE_MODEL:-assets/drawn_humanoid_pose.onnx}
if [[ ! -s "$model" ]]; then
    printf 'Cannot read pose model at %s. See scripts/pose/README.md.\n' "$model" >&2
    exit 1
fi

version=1.24.2
case "$(uname -s):$(uname -m)" in
    Darwin:arm64)
        platform=macos-arm64
        target=aarch64-apple-darwin
        runtime=onnxruntime-osx-arm64-$version
        digest=0af4fa503e8ea285245b47ee42d0a7461b8156a81270857da0c1d4ecf858abde
        rpath='@loader_path'
        tar_owner=(--uid 0 --gid 0 --uname root --gname root)
        ;;
    Linux:x86_64)
        platform=linux-x86_64
        target=x86_64-unknown-linux-gnu
        runtime=onnxruntime-linux-x64-$version
        digest=43725474ba5663642e17684717946693850e2005efbd724ac72da278fead25e6
        rpath=\$ORIGIN
        tar_owner=(--owner=root:0 --group=root:0)
        ;;
    *) printf 'Build on macOS arm64 or Linux x86_64.\n' >&2; exit 1 ;;
esac

out=$root/target/dist
mkdir -p "$out"
work=$(mktemp -d "$out/.package.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
runtime_archive=${BIRTHDAY_BASH_ORT_ARCHIVE:-$work/$runtime.tgz}
if [[ -z ${BIRTHDAY_BASH_ORT_ARCHIVE:-} ]]; then
    curl -fsSL --retry 2 -o "$runtime_archive" \
        "https://github.com/microsoft/onnxruntime/releases/download/v$version/$runtime.tgz"
fi
printf '%s  %s\n' "$digest" "$runtime_archive" | shasum -a 256 -c
tar -xzf "$runtime_archive" -C "$work"

npm --prefix web ci --no-audit --no-fund
npm --prefix web run build
ORT_LIB_PATH="$work/$runtime/lib" ORT_PREFER_DYNAMIC_LINK=1 \
    cargo rustc --release --locked --target "$target" --target-dir "$root/target/release-bundle" \
    --bin birthday-bash -- -C "link-arg=-Wl,-rpath,$rpath"

name=birthday-bash-$platform
bundle=$work/$name
mkdir -p "$bundle/assets" "$bundle/licenses"
cp "target/release-bundle/$target/release/birthday-bash" "$bundle/"
if [[ $platform == macos-arm64 ]]; then
    versioned_library=libonnxruntime.$version.dylib
    cp "$work/$runtime/lib/$versioned_library" "$bundle/"
    ln -s "$versioned_library" "$bundle/libonnxruntime.dylib"
else
    cp -P "$work/$runtime/lib/"libonnxruntime*.so* "$bundle/"
fi
cp "$work/$runtime/"{LICENSE,ThirdPartyNotices.txt} "$bundle/licenses/"
for asset in README.md backdrops motion music props; do
    cp -R "assets/$asset" "$bundle/assets/"
done
cp "$model" "$bundle/assets/drawn_humanoid_pose.onnx"
cp docs/release.md "$bundle/README.md"

# Use stable order, permissions, ownership, and archive timestamps.
cd "$work"
find "$name" -name .DS_Store -delete
find "$name" -type d -exec chmod 755 {} +
find "$name" -type f -exec chmod 644 {} +
chmod 755 "$bundle/birthday-bash"
TZ=UTC find "$name" -exec touch -h -t 200001010000 {} +
export COPYFILE_DISABLE=1
find "$name" -print | LC_ALL=C sort | \
    tar -c --format ustar --no-recursion "${tar_owner[@]}" -f "$name.tar" -T -
gzip -n "$name.tar"
mv "$name.tar.gz" "$out/"
printf '%s/%s.tar.gz\n' "$out" "$name"
