# Birthday Bash

Birthday Bash animates Drawings on a shared TV. Players draw figures on paper,
take pictures with their phones, and send the Drawings to a local server. The
server makes an animated Character from each Drawing. The Host controls which
Characters appear on the Stage.

The Stage holds up to 10 Characters. Characters move into a centered layout
when the roster changes. The Host can move Characters between the Stage and
Backstage and select a Show Mode. Each Show Mode controls the motion, backdrop,
props, and audio.

## Run Birthday Bash

1. Connect the server computer and the phones to the same local network.
2. Start the server.

   - From a release bundle, extract the archive. Open a terminal in the
     extracted directory and run `./birthday-bash`.
   - From a source build, run this command from the repository root.

     ```sh
     ./target/release/birthday-bash --assets-dir assets
     ```

3. Open the `/stage` address from the terminal output in Chrome.
4. Select **Start Stage & Audio**. To show the Stage on a TV, connect Chromecast
   to the same network. Use Chrome's **Cast** command to cast the Stage tab.
5. Open the `/host` address. Enter the PIN from the terminal output. Select
   **Unlock**. Select a Show Mode.
6. On each phone, open the `/join` link from the terminal output or scan the
   QR code on the Stage.
7. Take or select a picture of a figure on paper. Select **Preview Drawing**.
   Check the Rig. If necessary, drag its joints to the correct positions.
   Select **Send to Stage**.

The default server port is `8080`. Use `--port` to set a different port.
The server saves party data in `data/` in the current directory. Use
`--data-dir` to set a different directory.

## Build from source

Use the stable Rust toolchain, a C compiler and linker, and Node.js 26 with npm.
Use Python 3.15 to train the pose model and run the Python tests. Use Make to
run the model check and build the release bundle. The release build also uses
Bash, curl, shasum, tar, and gzip. Run the commands from the repository root.

### 1. Train and export the pose model

Birthday Bash uses one YOLO26n-pose model to find humanoid figures and their
17 keypoints. The server uses these keypoints to make a Humanoid Rig. If the
model file is absent, the server starts with automatic humanoid pose detection
off.

To use the released model, download `drawn_humanoid_pose.onnx` from the
[Birthday Bash release](https://github.com/joschi/birthday-bash/releases/tag/v0.1.0).
Put it in `assets/` and continue with step 2.

1. Make a directory for the training inputs.

   ```sh
   mkdir -p data/pose-inputs
   ```

2. Download `amateur_drawings_annotations.json` and `amateur_drawings.tar`
   into `data/pose-inputs/`. The archive is approximately 50 GB. Make sure
   that there is sufficient disk space for the archive and the extracted files.
   The [Amateur Drawings Dataset](https://github.com/facebookresearch/AnimatedDrawings#amateur-drawings-dataset)
   gives the download addresses.
3. Extract the archive. This step puts `amateur_drawings/` in
   `data/pose-inputs/`.

   ```sh
   tar -xf data/pose-inputs/amateur_drawings.tar -C data/pose-inputs
   ```

4. Download the [YOLO26n-pose checkpoint](https://github.com/ultralytics/assets/releases/download/v8.4.0/yolo26n-pose.pt)
   to `data/pose-inputs/yolo26n-pose.pt`.
5. Create and activate a Python virtual environment. Install the training
   dependencies while connected to the internet.

   ```sh
   python3.15 -m venv data/pose-venv-3.15
   . data/pose-venv-3.15/bin/activate
   python -m pip install -r scripts/pose/requirements.txt
   ```

6. Run the training script. Use a new work directory for each run. After the
   downloads are complete, this step can run offline.

   ```sh
   python scripts/pose/prepare.py \
     --annotations data/pose-inputs/amateur_drawings_annotations.json \
     --images data/pose-inputs \
     --weights data/pose-inputs/yolo26n-pose.pt \
     --work-dir data/pose-training \
     --device cpu
   ```

   To train with Apple silicon GPU acceleration, use `--device mps`. To train
   on the first CUDA GPU, use `--device 0`.

   The script converts the annotations to YOLO labels and makes training and
   validation sets. It trains from the checkpoint and exports the best
   checkpoint to `assets/drawn_humanoid_pose.onnx`.

The [pose model guide](scripts/pose/README.md) gives the steps to train on
a sample, compare candidate models, set the detection threshold, and check a
model for release.

### 2. Build the web app and server

Install the web dependencies. Build the web app before you build the server.
The server build includes the files from `web/dist/`.

```sh
npm --prefix web ci
make build-web
cargo build --release --locked --bin birthday-bash
```

The server binary is `target/release/birthday-bash`. Keep `assets/` available
when you start the server.

### 3. Check the trained model

Run the pose detector and Drawing upload tests.

```sh
make check-pose
```

Before release, run this check on an Apple M1 and on a Linux x86_64 computer
with AVX2.

### 4. Build a release bundle

Run this command on macOS arm64 or Linux x86_64.

```sh
make package
```

The archive in `target/dist/` contains the server, starter assets, trained pose
model, and ONNX Runtime libraries. Keep these files together after extraction.
Refer to the [release guide](docs/release.md) for the archive checks.

## License

Refer to the [application license](LICENSE.txt), the
[starter asset terms](assets/README.md), and the
[pose model terms](scripts/pose/README.md#get-the-inputs).
