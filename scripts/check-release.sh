#!/usr/bin/env bash
set -euo pipefail

fixture=${2:-$(cd "$(dirname "$0")/.." && pwd)/tests/fixtures/pose/upright.jpg}
fixture="$(cd "$(dirname "$fixture")" && pwd)/$(basename "$fixture")"
license="$(cd "$(dirname "$0")/.." && pwd)/LICENSE.txt"
archive=${1:?Pass the release archive to check.}
work=$(mktemp -d)
server=
trap 'if [[ -n "$server" ]]; then kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; fi; rm -rf "$work"' EXIT

tar -xzf "$archive" -C "$work"
bundle="$work/$(basename "$archive" .tar.gz)"
test -r "$bundle/assets/drawn_humanoid_pose.onnx"
case $(uname -s) in
    Darwin) test -r "$bundle/libonnxruntime.dylib" ;;
    Linux) test -r "$bundle/libonnxruntime.so" ;;
esac

cd "$work"
env -i PATH=/usr/bin:/bin "$bundle/birthday-bash" --port 0 --data-dir "$work/data" >server.log 2>&1 &
server=$!
url=
for ((attempt = 0; attempt < 300; attempt++)); do
    url=$(sed -n 's|^Stage .*: \(http://127\.0\.0\.1:[0-9]*\)/stage$|\1|p' server.log)
    [[ -z "$url" ]] || break
    kill -0 "$server" 2>/dev/null || break
    sleep 0.1
done
if [[ -z "$url" ]] || grep -q 'Pose model missing' server.log; then
    cat server.log >&2
    exit 1
fi

for route in join host stage; do
    curl -fsS --max-time 10 "$url/$route" -o "$route.html"
    grep -q 'Birthday Bash' "$route.html"
done
curl -fsS --max-time 10 "$url/source" -o source.html
grep -q 'href="/source/birthday-bash-source.tar.gz"' source.html
curl -fsS --max-time 10 "$url/license.txt" -o license.txt
cmp "$license" license.txt
cmp "$license" "$bundle/LICENSE.txt"
curl -fsS --max-time 30 "$url/source/birthday-bash-source.tar.gz" -o source.tar.gz
cmp "$bundle/assets/birthday-bash-source.tar.gz" source.tar.gz
tar -xzf source.tar.gz
cmp "$license" birthday-bash-source/LICENSE.txt
cmp "$bundle/assets/drawn_humanoid_pose.onnx" birthday-bash-source/assets/drawn_humanoid_pose.onnx
for source in README.md Cargo.lock src/main.rs web/package-lock.json web/scripts/check-dependencies.mjs web/src/main.ts scripts/package-release.sh; do
    test -s "birthday-bash-source/$source"
done
# Request the script named by the embedded HTML.
script=$(sed -n 's|.*src="\(/assets/[^" ]*\.js\)".*|\1|p' stage.html)
test -n "$script"
curl -fsS --max-time 10 "$url$script" -o frontend.js
test -s frontend.js
for asset in backdrops/dance.svg motion/dance.bvh music/dance.ogg props/cake.svg; do
    curl -fsS --max-time 10 "$url/assets/$asset" -o starter-asset
    test -s starter-asset
done
curl -fsS --max-time 30 -F "drawing=@$fixture" -F 'name=Release Check' "$url/api/characters" -o character.json
grep -q '"rig_type":"humanoid"' character.json
printf 'Release smoke check passed for %s\n' "$(basename "$bundle")"
