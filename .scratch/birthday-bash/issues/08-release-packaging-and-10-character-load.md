# 08: Cross-Platform Release Packaging & 10-Character Load Verification

**What to build:** Package reproducible, minimal-dependency native release bundles for Linux `x86_64` (AMD Ryzen 7 5825U) and macOS `arm64` (Apple M1) consisting of the compiled Rust binary (with embedded frontend), bundled `libonnxruntime` shared library, and adjacent external `assets/` directory. Run a concurrency and performance verification suite simulating 10 simultaneous smartphone uploads and 10 active **Characters** animating in Chrome WebGL2 at smooth frame rates alongside browser-compatibility checks across iOS/iPad Safari and Android/desktop Chrome.

**Blocked by:** 05: Phone Preview, Cutout Sensitivity, Joint Nudging & In-Place Update, 07: Curated Show Modes & Audio Sync

**Status:** ready-for-human

- [x] Release packaging scripts produce self-contained Linux `x86_64` and macOS `arm64` bundles runnable without Python, Node, Docker, or system OpenCV/HEIF libraries
- [x] The bounded ONNX processing pool completes ten concurrent **Drawing** uploads while the live Stage receives a Host playback update over WebSocket
- [x] Automated Playwright stress test renders 10 **Characters** (**Humanoid** + **Wobble Rigs**) across active **Show Modes** cleanly without WebGL context loss or console errors
- [ ] Smoke checklist documents and verifies `/join`, `/host`, and `/stage` behavior across iOS Safari, iPad Safari, Android Chrome, macOS Chrome, and Windows Chrome (including Chrome tab casting)
- [ ] Run the release and load checks on the physical AMD Ryzen 7 5825U Linux machine. Measure Chrome Stage frame rates with ten Characters.
- [ ] Measure Stage frame rates while casting from both target machines to a Chromecast receiver. On the TV, check that motion is smooth and audio stays synchronized.

The release maintainer owns the open Ryzen, mobile browser, Windows Chrome, and Chromecast checks and records the results in this ticket.

## Comments

Implementation commits on `main`.

- `78fb840` adds native release packaging and the ten-Character load checks.
- `890c4a5` verifies uploads over HTTP and checks motion during active playback.

### Verification

- Both native bundles passed the extracted-release smoke check and produced matching SHA-256 digests on two builds per platform. The checks ran on macOS 27.2.1 with an M1 Pro and on emulated Linux x86_64 with Debian 12. The pose model SHA-256 was `f58819020e7eaa511745f868146b115f7eacf04682fffc6ca4038c6765422f07`. See the [release guide](../../../docs/release.md).
- macOS archive SHA-256 `2dff0333ced68a2b1b69c2d044e58cdf45ec1317db0eef13ffc624a46d92169e`.
- Linux archive SHA-256 `f4162f37f96b167b841e48cdce05ee9d0ee58d3f86b9a9acbee87fc7055a44cf`.
- The real ONNX load test passed on both systems. On the M1 Pro all ten HTTP previews completed within 1.66 seconds, and the WebSocket update took 1.1 ms. On emulated Linux all previews completed within 0.90 seconds, and the WebSocket update took 18.3 ms.
- Chrome 159 on the M1 Pro used the Metal WebGL2 renderer at 1920 × 1080. Each Show Mode averaged 120 FPS with ten Characters. The 95th-percentile frame interval was 9.2 ms for Dance Party, 9.1 ms for Birthday Bash, and 9.2 ms for Rhyme Theater.
- `make check`, `make check-pose`, mobile WebKit, and the local macOS Chrome route smoke checks passed on 2026-12-14. The [release verification checklist](../../../docs/release-verification.md) records the remaining device and casting checks.

### Standards

The review used base `45ab24ba0a288eaa8fcbdd2908ab978c580a6672`. It found one terminology issue and four possible code smells. The follow-up shares the repeated Playwright server setup, keeps each Drawing with its expected Rig type, and uses the full Show Mode term in the performance procedure.

### Spec

The review found four gaps. The follow-up sends each upload over HTTP and measures the WebSocket update after the first preview succeeds. The Stage test requires playback cues and checks that every sampled Character stays visible. The checklist records automated macOS Chrome coverage and calls for frame measurements during casting. Physical-device and Chromecast checks remain open.
