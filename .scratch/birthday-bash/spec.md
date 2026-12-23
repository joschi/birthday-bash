# Birthday Bash Specification

**Status:** ready-for-agent

---

## Problem Statement

Bringing hand-drawn paper artwork to life at a family gathering or birthday party today requires either cloud-hosted services (which upload children's drawings and photos to external servers, lack multi-player party orchestration, or restrict reuse) or Meta's research-oriented `AnimatedDrawings` Python/TorchServe pipeline (which is single-user, requires heavy Python/Docker dependencies, and does not provide a shared TV party stage). Hosts need a 100% local, privacy-preserving, multi-player web experience where up to 10 guests can draw characters on paper, capture them with their own phones over local Wi-Fi, and watch them perform together on a living room TV.

## Solution

Birthday Bash is a self-hosted, single-binary Rust web server paired with a TypeScript/WebGL2 browser frontend that runs entirely on a local laptop (Linux or macOS) with zero cloud calls. **Players** scan a QR code on their smartphones to open `/join`, photograph their **Drawing**, quickly inspect and adjust the cutout or skeleton joints in a phone preview, and send their **Character** onto a live WebGL2 **Stage** for up to 10 **Characters** (`/stage`) cast from Chrome to a TV. A **Host** uses a PIN-protected Director panel (`/host`) to switch curated **Show Modes** (*Birthday Bash*, *Dance Party*, *Rhyme Theater*), personalize birthday banners, and manage which **Characters** perform on **Stage** or wait **Backstage**, with all assets and **Characters** saved locally on disk across restarts.

---

## User Stories

1. As a **Host**, I want to start a single local server binary on my Linux or macOS laptop with minimal dependencies, so that I can run the party app reliably without Python, Docker, or internet access.
2. As a **Host**, I want the server to detect its local Wi-Fi IP address and print both the join URL and a 4-digit **Host** PIN on startup, so that I can set up the room in seconds.
3. As a **Host**, I want to open `/stage` in Chrome and cast that tab to my living room TV via Chromecast, so that all guests watch the **Stage** together with synchronized video and audio without needing a custom Cast receiver.
4. As a **Host**, I want `/stage` to display a clean one-click audio-unlock overlay on initial load, so that Chrome's autoplay policy does not silently mute music when I start a **Show Mode** from `/host`.
5. As a **Host**, I want `/stage` to show a toggleable corner QR code and LAN join URL, so that **Players** can join effortlessly by pointing their phone cameras at the TV.
6. As a **Player** using iOS Safari, iPad Safari, or Android Chrome, I want to open `/join` over plain HTTP on the local Wi-Fi without installing any app or logging in, so that anyone at the party can participate immediately.
7. As a **Player**, I want `/join` to show a brief drawing tip before I take a picture, so that my **Drawing** isolates cleanly from the paper.
8. As a **Player**, I want to tap a camera button that launches my smartphone's native camera picker, so that I can photograph my paper **Drawing** seamlessly over plain HTTP without browser permission blocks.
9. As a **Player** on an iPhone or iPad, I want HEIC and high-megapixel photos to upload quickly and work reliably, so that my **Drawing** never fails due to unsupported image formats or slow Wi-Fi transfers.
10. As a **Player**, I want the server to automatically remove paper background/shadows and isolate my **Drawing** into a clean cutout, so that I do not have to manually trace around my artwork.
11. As a **Player**, I want the system to automatically detect humanoid anatomy and generate a 17-joint **Humanoid Rig**, so that my drawn person can wave, jump, and dance naturally.
12. As a **Player** who drew a non-humanoid figure (such as a dinosaur, cake, robot, or ghost), I want the system to fall back automatically to a 3-bone squash-and-stretch **Wobble Rig**, so that my **Drawing** still dances and bounces playfully on **Stage**.
13. As a **Player** who accidentally photographed a blank surface or unreadable blur, I want a clear retry prompt explaining how to retake the photo, so that an empty rectangle never appears on the TV.
14. As a **Player**, I want to see a quick preview of my extracted cutout and **Rig** on my phone before sending it to the **Stage**, so that I can verify it looks right.
15. As a **Player**, I want to enter or edit my **Character**'s name in the phone preview, so that guests know whose **Character** is performing.
16. As a **Player**, I want to rotate my **Drawing** by 90 degrees, adjust a cutout sensitivity slider, and switch between **Humanoid Rig** and **Wobble Rig** in the preview, so that lighting or orientation quirks are fixed in seconds.
17. As a **Player**, I want to drag misplaced skeleton joints directly on my phone preview screen, so that misaligned shoulders, elbows, or feet are corrected before appearing on **Stage**.
18. As a **Player**, I want preview tweaks to update rapidly without re-uploading my original photo over Wi-Fi, so that editing feels snappy.
19. As a **Player**, I want my phone to remember my last **Character** and let me choose between updating it in-place or creating a new **Character**, so that fixing a detail after seeing it on TV does not create duplicates.
20. As a **Player**, I want my **Character** to travel onto the **Stage** when there is room, so that my arrival does not interrupt the show.
21. As a **Player**, I want my **Character** to be saved **Backstage** if 10 **Characters** are on **Stage**, so that my artwork is never lost and the **Host** can rotate me onto the **Stage**.
22. As a **Host**, I want `/host` to be protected by the startup 4-digit PIN (with an optional CLI flag to disable PIN gating), so that curious guests cannot accidentally hijack the **Stage**.
23. As a **Host**, I want to see all **Characters** currently on **Stage** and **Backstage** in `/host`, swap anyone onto or off the **Stage**, spotlight a **Character**, or delete unwanted **Characters** from disk, so that I can curate the party lineup.
24. As a **Host**, I want a "Clear Stage" control in `/host` that moves all **Characters** **Backstage**, so that I can reset the **Stage** cleanly between rounds or parties.
25. As a **Host**, I want to toggle **Character** nameplates and the QR join overlay on `/stage` from `/host`, so that the TV view stays uncluttered during performances.
26. As a **Host**, I want **Characters** on **Stage** to perform gentle idle loops when no **Show Mode** track is playing, so that the **Stage** feels alive while guests are still drawing and uploading.
27. As a **Host**, I want **Characters** of varying drawing proportions to be normalized to a consistent visual height in a 1-to-10 formation on **Stage**, so that tiny stick figures and large drawings look balanced together.
28. As a **Host**, I want to switch between curated **Show Modes** (*Dance Party*, *Birthday Bash*, *Rhyme Theater*), select built-in tracks/backdrops, and play/pause performances from `/host`, so that I can direct the show effortlessly from my laptop or tablet.
29. As a **Host**, I want to enter a customizable Birthday Name and optional age in `/host` for *Birthday Bash* **Show Mode**, so that the **Stage** displays a personalized birthday banner alongside cake props and confetti.
30. As a **Host** and **Player**, I want *Birthday Bash* and *Rhyme Theater* in v1 to play starter royalty-free music and synchronized captions/lyrics with spotlighting and audio-reactive bounce, so that the modes are engaging immediately while leaving custom voice/TTS extensions cleanly decoupled.
31. As a **Host**, I want all uploaded **Drawings**, **Rigs**, **Characters**, and room settings to persist across server restarts on local disk, so that an accidental restart mid-party or revisiting a past party loses nothing.
32. As a **Developer / Operator**, I want 10 **Characters** to animate smoothly at 60 FPS on both an AMD Ryzen 7 5825U Linux machine and an Apple M1 macOS machine while Chrome tab-casts to Chromecast, and I want the deformation backend pluggable so ARAP can replace GPU LBS later if desired.

---

## Implementation Decisions

### Offline Model & Asset Preparation Pipeline
- **Unified Pose Model (`ADR-0001`):** A one-time offline Python preparation toolchain converts Meta's MIT-licensed Amateur Drawings Dataset into YOLO-Pose format (supporting a configurable stratified subset flag for fast local iteration on Apple M1 MPS before optional full-dataset scaling), fine-tunes `YOLOv8n-pose`, and exports a single `drawn_humanoid_pose.onnx` model predicting bounding box and 17 COCO keypoints.
- **Starter Asset Bundle:** An external `assets/` directory placed alongside the server binary stores `drawn_humanoid_pose.onnx`, MIT-licensed `.bvh` clips from `AnimatedDrawings` plus permissive CMU (`cgspeed`) dance/cheer/idle `.bvh` clips, CC0 2D backdrops/props (Kenney.nl packs and vector backdrops), and pre-rendered CC0/public-domain `.ogg` music tracks (FreePD / OpenGameArt / offline FluidSynth MIDI renders). Storing assets externally allows adding music, `.bvh` motions, or backdrops without recompiling Rust.

### Rust Runtime Server & Persistence
- **Single-Binary Web Server:** Built in Rust with `axum`, `tokio`, and `tower-http`, embedding the compiled TypeScript/Vite frontend via `rust-embed` while serving `assets/` and persisted character textures from disk.
- **Single Active Room State & Persistence:** An embedded SQLite database (`rusqlite` with `bundled` feature) persists `characters` (id, name, rig type, position in **Stage** order `0..9` or `NULL` for **Backstage**, creation/update timestamps), `room_state` (active **Show Mode**, track, backdrop, playback state, spotlight character id, UI overlay toggles), and `settings` (Birthday Name, Birthday Age). Raw **Drawings**, RGBA cutout textures, and serialized **Rig** JSON payloads live per character on local disk.
- **Concurrency:** Image preprocessing, ONNX inference, and mesh generation execute on a bounded `rayon` / blocking worker pool so simultaneous smartphone uploads do not block HTTP or WebSocket broadcasting.
- **Host Auth & LAN Discovery:** On startup, the server detects the host's LAN IPv4 address (`local-ip-address`), generates an SVG QR code (`qrcode`) for `/join`, and prints a random 4-digit **Host** PIN (bypassable via `--no-pin`). `/host` mutations authenticate via a session token issued after PIN verification.

### Automated Preprocessing & Rigging Module
- **Browser Normalization (`/join`):** Before upload, the browser decodes and downscales the selected photo via `createImageBitmap` and an HTML5 `<canvas>` (white background fill, max 1600px longest side, JPEG output), leveraging iOS Safari's native HEIC codec without requiring `libheif` C++ libraries on Linux.
- **Server Vision Pipeline:**
  1. Apply fallback EXIF orientation normalization (`exif`) and fast SIMD resizing (`fast_image_resize`).
  2. Run `drawn_humanoid_pose.onnx` via `ort` (CoreML execution provider with CPU fallback on Apple M1; multi-threaded CPU AVX2 on Ryzen 7 5825U; `libonnxruntime` bundled adjacent to the binary via `copy-dylibs`).
  3. Perform shadow-invariant paper segmentation (`imageproc`): estimate uneven paper illumination via background closing/blur division, apply adaptive thresholding controlled by the sensitivity parameter, close broken strokes, flood-fill from crop borders to preserve interior white fill, and extract dominant connected components. Reject empty/unreadable cutouts below a minimum foreground area threshold.
  4. Build **Humanoid Rig** (17 hierarchical joints derived from COCO keypoints) when detection and keypoint confidence exceed thresholds; otherwise automatically build a 3-bone vertical **Wobble Rig** (`root` → `torso` → `head`) spanning the mask bounds.
  5. Triangulate the silhouette-constrained interior mesh using `spade`, compute normalized per-vertex Linear Blend Skinning (LBS) bone weights (up to 4 bones per vertex, segmented to avoid cross-limb tearing), and tag triangles with limb depth-order groups (`AnimatedDrawings` z-order convention).
- **Preview Re-Processing Contract:** The server caches the normalized **Drawing** on upload and exposes a lightweight re-process endpoint accepting `rotation_steps`, `threshold_offset`, `rig_type` (`humanoid` | `wobble`), and optional `nudged_joints`, returning updated cutout texture URL and **Rig** data without re-uploading image bytes. Committing ("Send to Stage" or "Update My Character") adds a new **Character** to the end of the **Stage** order or saves it **Backstage** if the **Stage** is full, and broadcasts a WebSocket room delta.

### Browser Clients & Pluggable WebGL2 Stage
- **Mobile Upload & Preview (`/join`):** Responsive TypeScript SPA compatible with iOS/iPad Safari and Android Chrome. Displays drawing guidance, native `<input type="file" accept="image/*" capture="environment">`, interactive 2D Canvas preview (checkerboard cutout, draggable joint dots, rotate 90°, sensitivity slider, rig toggle, name field), and `localStorage`-backed "Update My Character" vs. "Create New Character".
- **Stage Renderer (`/stage`):** Fullscreen `Three.js` WebGL2 scene (`OrthographicCamera`) + Web Audio API playback behind a one-click audio-unlock overlay.
  - **Pluggable Deformation Interface (`ADR-0002`):** Defines a `CharacterDeformer` abstraction (`init`, `updatePose`, `dispose`). Phase 1–3 implements `GpuLbsDeformer` using `Three.js` `SkinnedMesh` and `Skeleton`; a future `ArapWasmDeformer` (Rust/WASM `faer` solver) can implement the identical interface without changing **Rig** JSON or choreography.
  - **BVH Retargeting & Wobble Motion:** Parses `.bvh` files via `Three.js` `BVHLoader` and retargets 3D bone orientations onto each **Character**'s unique 2D rest-pose bone vectors and limb lengths; **Wobble Rigs** run procedural squash-and-stretch/tilt motion driven by BPM/audio amplitude.
  - **Formation & Show Modes:** Uses one centered row for up to five **Characters** and two centered, staggered rows for six to ten. Live roster changes use travel motion for each **Rig**. See [Stage layout and travel](issues/09-dynamic-stage-layout.md). Supports lobby idle loops, seamless mid-show arrivals, toggleable nameplates, toggleable QR overlay, and three curated **Show Modes** (*Dance Party*, *Birthday Bash* with customizable Birthday Name/Age banner + cake + confetti, and *Rhyme Theater* with spotlight turn-taking + synchronized captions). All audio/speech cues sit behind a `PerformanceTrack` cue interface ready for Phase 4 extensions.
- **Host Console (`/host`):** PIN-authenticated control panel communicating via HTTP + WebSocket to switch **Show Modes**, choose music/backdrops, control playback, update Birthday Name/Age, swap **Characters** between **Stage** and **Backstage**, spotlight or delete **Characters**, Clear Stage, and toggle QR/nameplate overlays.

---

## Testing Decisions

- **Good Tests Principle:** Tests verify external observable behavior (HTTP/WebSocket contracts, persistence invariants, generated mesh/texture validity, rendered UI state) rather than internal helper functions.
- **Backend API & Rigging Seam (`PoseDetector` trait):** The server injects a single `PoseDetector` trait at app construction (`StubPoseDetector` in fast unit/integration tests vs. `OrtPoseDetector` in real-model verification). All upload, segmentation, **Humanoid Rig** / **Wobble Rig** selection, empty-**Drawing** rejection, preview re-processing, SQLite/disk persistence across restart, **Stage** order and capacity, **Backstage** routing, **Host** PIN auth, and WebSocket broadcast behaviors are tested end-to-end through the `axum` HTTP/WebSocket router against a temporary filesystem and SQLite database.
- **Real ONNX Golden Verification:** A dedicated integration test exercises `OrtPoseDetector` with the real `drawn_humanoid_pose.onnx` on a small golden fixture set of paper **Drawings** (upright, shadowed, rotated, non-humanoid, blank) on both Linux `x86_64` and Apple M1.
- **Browser End-to-End Seam (`Playwright`):** Drives `/join`, `/host`, and `/stage` (WebGL2 enabled in Chromium) against a live test server to verify mobile canvas normalization, joint dragging, PIN login, **Stage**/**Backstage** swaps, and 10-**Character** **Show Mode** rendering with zero console or WebGL errors.
- **Frontend Motion & Deformer Contract:** Unit/contract tests verify BVH-to-2D retargeting math and `CharacterDeformer` lifecycle guarantees (bounded vertex transforms, disposal without WebGL leaks).

---

## Out of Scope

- **Phase 4 Audio/Speech Extensions (Deferred Q4/Q5):** Live player voice recording on mobile phones (and local LAN HTTPS setup), local offline TTS synthesis, and procedural cartoon mouth overlays.
- **Multiple Concurrent Rooms:** Only a single active party room on the local server is supported.
- **Google Cast Custom Receiver:** Standard Chrome tab casting of `/stage` is used instead of building a Cast Receiver SDK app.
- **Freehand Pixel Mask Painting & Manual Crop Box:** `/join` preview uses automated crop/segmentation plus sensitivity slider, rotation, rig toggle, and joint nudging.
- **Cloud Services or Generative AI:** All image processing, inference, and rendering happen strictly locally with non-generative computer vision.

---

## Further Notes

- **Target Runtime Hardware & OS:** Linux `x86_64` (AMD Ryzen 7 5825U with Radeon Graphics) and macOS `arm64` (Apple MacBook Pro M1, 16 GiB RAM), distributed as native release bundles (`birthday-bash` binary, `libonnxruntime.so`/`.dylib`, and `assets/`).
- **Supported Browsers:** iOS Safari, iPad Safari, Android Chrome (`/join`, `/host`), and macOS/Windows Chrome (`/stage`, `/host`).
- **Licensing Hygiene:** Meta's `AnimatedDrawings` code, weights, and Amateur Drawings Dataset are MIT-licensed; CMU `cgspeed` BVH data is free for all uses without resale; Kenney assets and FreePD/FluidSynth starter tracks are CC0/public-domain. Avoid commercial-restricted datasets (such as SFU MoCap or Bandai Namco Motion Dataset) in bundled assets.
- **Domain Vocabulary & ADRs:** Maintain strict alignment with [GLOSSARY.md](file:///Users/joschi/src/birthday-bash/GLOSSARY.md), [0001-yolo-pose-onnx-over-mar.md](file:///Users/joschi/src/birthday-bash/docs/adr/0001-yolo-pose-onnx-over-mar.md), and [0002-threejs-pluggable-lbs-over-arap.md](file:///Users/joschi/src/birthday-bash/docs/adr/0002-threejs-pluggable-lbs-over-arap.md).
