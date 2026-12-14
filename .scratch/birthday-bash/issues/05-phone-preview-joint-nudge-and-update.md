# 05: Phone Preview, Cutout Sensitivity, Joint Nudging & In-Place Update

**What to build:** Insert a quick phone preview step on `/join` before committing a **Character** to **Stage**: after initial upload, the **Player** inspects their cutout over a checkerboard, enters or edits the **Character** name, rotates by 90 degrees, adjusts a cutout sensitivity slider, switches between **Humanoid Rig** and **Wobble Rig**, and drags any skeleton joint handle directly on screen. Tweaks re-bake texture, mesh, and weights rapidly on the server using the cached **Drawing** without re-uploading image bytes, and `localStorage` lets the **Player** choose **"Update My Character"** (replacing their existing **Character** in-place) or **"Create New Character"** before tapping **"Send to Stage"**.

**Blocked by:** 04: Humanoid Auto-Rigging, GPU LBS & BVH Motion Retargeting

**Status:** resolved

- [x] Uploading on `/join` opens an interactive preview stage instead of publishing immediately to `/stage`
- [x] Preview controls support **Character** name entry, 90-degree rotation, cutout sensitivity adjustment, **Humanoid Rig** / **Wobble Rig** toggle, and touch/mouse dragging of joint handles
- [x] Server re-process endpoint updates mask, mesh, and weights from the cached **Drawing** on disk without requiring the phone to re-upload the image
- [x] Browser `localStorage` tracks the **Player**'s previously committed **Character**, allowing in-place updates (propagating live to `/stage` via WebSocket) as well as creating a fresh **Character**
- [x] Playwright mobile-viewport tests verify preview tweaks, joint nudging, and in-place **Character** updates

## Comments

Implementation commits on `main` are `97bc2a8` and `01b3949`.

- `make check` passed after review. It ran the Rust tests, lint, type checks, and all nine Playwright tests.
- Mobile Chromium emulation verified rotation, sensitivity, the Rig selector, touch and mouse movement, the remembered Character, and live replacement in the same Stage slot. It also verified creation of a separate Character.
- Rust tests verified that sensitivity changes the cutout after a server restart, duplicate submissions publish once, an invalid edit key cannot replace a Character, and startup removes stale assets while it keeps the current Character.
- Both release tests with the local ONNX model passed on macOS arm64.

### Standards

The review found no documented standards violations and six possible code smells. The follow-up shares asset file names, groups the publication inputs, keeps the Rig type until SQLite needs its text value, isolates publication state, and names the registration outcomes. The Rig receives only its own settings, and the preview returns the joint and cutout data that the phone uses.

### Spec

The review found four issues. The follow-up hides the old preview after a failed retake, separates joint handles that have the same position, discards stale assets on startup, and checks that the mobile sensitivity control sends its value to the server.

### Decisions and open checks

- When the Player selects Humanoid Rig and the detector has no confident pose, the preview starts with default joints that the Player can move.
- On startup, the server discards preview caches and unreferenced Character assets that are at least 24 hours old.
- Physical phone checks remain open for the native camera picker and touch interaction on iOS Safari, iPad Safari, and Android Chrome. The acceptance checks used mobile Chromium emulation.
