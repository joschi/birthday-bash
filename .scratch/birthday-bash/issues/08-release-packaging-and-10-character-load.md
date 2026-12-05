# 08: Cross-Platform Release Packaging & 10-Character Load Verification

**What to build:** Package reproducible, minimal-dependency native release bundles for Linux `x86_64` (AMD Ryzen 7 5825U) and macOS `arm64` (Apple M1) consisting of the compiled Rust binary (with embedded frontend), bundled `libonnxruntime` shared library, and adjacent external `assets/` directory. Run a concurrency and performance verification suite simulating 10 simultaneous smartphone uploads and 10 active **Characters** animating in Chrome WebGL2 at smooth frame rates alongside browser-compatibility checks across iOS/iPad Safari and Android/desktop Chrome.

**Blocked by:** 05: Phone Preview, Cutout Sensitivity, Joint Nudging & In-Place Update, 07: Curated Show Modes & Audio Sync

**Status:** ready-for-agent

- [ ] Release packaging scripts produce self-contained Linux `x86_64` and macOS `arm64` bundles runnable without Python, Node, Docker, or system OpenCV/HEIF libraries
- [ ] Concurrent 10-upload benchmark verifies `rayon` / ONNX worker pool completes 10 simultaneous **Drawing** uploads cleanly without blocking WebSocket stage updates
- [ ] Automated Playwright stress test renders 10 **Characters** (**Humanoid** + **Wobble Rigs**) across active **Show Modes** cleanly without WebGL context loss or console errors
- [ ] Smoke checklist documents and verifies `/join`, `/host`, and `/stage` behavior across iOS Safari, iPad Safari, Android Chrome, macOS Chrome, and Windows Chrome (including Chrome tab casting)
