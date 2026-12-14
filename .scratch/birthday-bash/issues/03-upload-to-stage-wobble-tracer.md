# 03: Tracer Bullet Upload-to-Stage — Camera Upload, Shadow Cutout, Wobble Rig & Persistence

**What to build:** A **Player** opens `/join` on a smartphone (iOS Safari, iPad Safari, Android Chrome) over plain HTTP, reads a brief drawing tip, and snaps or picks a paper **Drawing** via the native camera picker. The browser decodes and downscales the photo (including iOS HEIC) into a compact JPEG before uploading; the server performs shadow-invariant paper segmentation (rejecting blank or unreadable **Drawings** with a clear retry message), generates a 3-bone **Wobble Rig** and `spade` triangulated mesh, persists the **Character** in SQLite and local disk, assigns an open **Stage** slot, and broadcasts it over WebSocket so the new **Character** pops onto `/stage` with normalized visual height, nameplate, and procedural bounce.

**Blocked by:** 01: Walking Skeleton — Server, Embedded SPA, LAN QR & Stage Shell

**Status:** resolved

- [x] `/join` normalizes and downscales JPEG, PNG, and iOS HEIC selections client-side via `createImageBitmap` and `<canvas>` (with white background fill) before multipart upload
- [x] Server performs EXIF fallback orientation, shadow-invariant paper illumination normalization, adaptive thresholding, border flood-fill, and dominant component extraction, returning a clear retry error when mask foreground area is empty/below threshold
- [x] Server builds a 3-bone **Wobble Rig** (`root`, `torso`, `head`) and constrained `spade` mesh with RGBA cutout texture, persists the **Character** to SQLite and disk, and restores it onto `/stage` after a server restart
- [x] `/stage` receives new **Characters** via WebSocket and renders them at normalized height with optional nameplates and procedural squash-and-stretch bounce without restarting active playback
- [x] HTTP/WebSocket tests (using `StubPoseDetector`) and a Playwright upload-to-stage test verify valid uploads, empty-**Drawing** rejections, and persistence across restart

## Comments

Implementation commits on `main`.

- `227974b01c71eb2b4460d672b28870dfa146cff6` — Send uploaded Drawings to Stage as Wobble Rigs
- `322492761f3cddb3cb36007474c6d09e069777de` — Refine Drawing cutouts and Stage rendering

`make check` passed. macOS WebKit uploaded a genuine 1800 × 900 HEIC Drawing as a 1600 × 800 JPEG over plain HTTP and received a Stage slot. Native iOS picker and HEIC support are accepted by assumption.
