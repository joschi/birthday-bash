# 03: Tracer Bullet Upload-to-Stage — Camera Upload, Shadow Cutout, Wobble Rig & Persistence

**What to build:** A **Player** opens `/join` on a smartphone (iOS Safari, iPad Safari, Android Chrome) over plain HTTP, reads a brief drawing tip, and snaps or picks a paper **Drawing** via the native camera picker. The browser decodes and downscales the photo (including iOS HEIC) into a compact JPEG before uploading; the server performs shadow-invariant paper segmentation (rejecting blank or unreadable **Drawings** with a clear retry message), generates a 3-bone **Wobble Rig** and `spade` triangulated mesh, persists the **Character** in SQLite and local disk, assigns an open **Stage** slot, and broadcasts it over WebSocket so the new **Character** pops onto `/stage` with normalized visual height, nameplate, and procedural bounce.

**Blocked by:** 01: Walking Skeleton — Server, Embedded SPA, LAN QR & Stage Shell

**Status:** ready-for-agent

- [ ] `/join` normalizes and downscales JPEG, PNG, and iOS HEIC selections client-side via `createImageBitmap` and `<canvas>` (with white background fill) before multipart upload
- [ ] Server performs EXIF fallback orientation, shadow-invariant paper illumination normalization, adaptive thresholding, border flood-fill, and dominant component extraction, returning a clear retry error when mask foreground area is empty/below threshold
- [ ] Server builds a 3-bone **Wobble Rig** (`root`, `torso`, `head`) and constrained `spade` mesh with RGBA cutout texture, persists the **Character** to SQLite and disk, and restores it onto `/stage` after a server restart
- [ ] `/stage` receives new **Characters** via WebSocket and renders them at normalized height with optional nameplates and procedural squash-and-stretch bounce without restarting active playback
- [ ] HTTP/WebSocket tests (using `StubPoseDetector`) and a Playwright upload-to-stage test verify valid uploads, empty-**Drawing** rejections, and persistence across restart
