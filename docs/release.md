# Birthday Bash native release

## Run the bundle

Extract the archive for your system. Keep `birthday-bash`, the ONNX Runtime libraries, and `assets/` in the same directory. From a terminal, run `./birthday-bash`. The server prints the `/join` link, the `/host` PIN, and the `/stage` address. By default, the server saves party data in `data/` in the current directory. Use `--data-dir` to select a different location.

Run the server and connect the phones and Chromecast receiver to the same Wi-Fi network. Open `/stage` in Chrome and select **Start Stage & Audio**. Use Chrome's **Cast** command to cast the Stage tab.

The runtime uses the macOS system frameworks on Apple silicon and the standard GNU system libraries on Linux x86_64. The bundle includes the frontend, starter assets, pose model, and ONNX Runtime libraries. Python, Node.js, Docker, OpenCV, and HEIF libraries are unnecessary on the host.

## Source and license

Birthday Bash is licensed under the GNU Affero General Public License, version 3 or later. See `LICENSE.txt`. The bundle includes its application source in `assets/birthday-bash-source.tar.gz`. Open **Source and license** in the app to download the archive from the same server. See `assets/README.md` and `licenses/` for the starter asset and ONNX Runtime terms.

## Build and check from a checkout

Build separately on Linux x86_64 and macOS arm64. Use the oldest OS version you plan to support for each build. Use the same source, Rust and Node.js toolchains, OS SDK, and pose model for repeat builds. Prepare the pose model with `scripts/pose/README.md`. Put it in `assets/drawn_humanoid_pose.onnx` or set `BIRTHDAY_BASH_POSE_MODEL` to its path. Keep a SHA-256 digest of that file with the build records.

Run `make package`. The script uses the Rust and npm lockfiles. It keeps the pinned ONNX Runtime archive in `target/release-cache/` and checks its SHA-256 digest before each build. Set `BIRTHDAY_BASH_ORT_ARCHIVE` to use a local copy of that download. The script puts one archive in `target/dist/` for the current platform.

Run `scripts/check-release.sh target/dist/birthday-bash-macos-arm64.tar.gz` on macOS, or use `target/dist/birthday-bash-linux-x86_64.tar.gz` on Linux. The check extracts the archive, runs the server from another directory with a clean environment, requests the three pages and local assets, and uploads a Drawing through the real pose model.

Run `make check-package` to test the same packaging and smoke checks as CI. It builds twice with the checked-in pose fixture in temporary directories, compares the archives, and tests the extracted bundle.

For repeated Linux builds in a temporary environment, keep the Cargo home, Cargo target directory, and `target/release-cache/` on persistent storage. Use `CARGO_HOME` and `CARGO_TARGET_DIR` to point Cargo to those directories. Finish the builds before you run browser checks on the same machine.
