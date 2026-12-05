# 05: Phone Preview, Cutout Sensitivity, Joint Nudging & In-Place Update

**What to build:** Insert a quick phone preview step on `/join` before committing a **Character** to **Stage**: after initial upload, the **Player** inspects their cutout over a checkerboard, enters or edits the **Character** name, rotates by 90 degrees, adjusts a cutout sensitivity slider, switches between **Humanoid Rig** and **Wobble Rig**, and drags any skeleton joint handle directly on screen. Tweaks re-bake texture, mesh, and weights rapidly on the server using the cached **Drawing** without re-uploading image bytes, and `localStorage` lets the **Player** choose **"Update My Character"** (replacing their existing **Character** in-place) or **"Create New Character"** before tapping **"Send to Stage"**.

**Blocked by:** 04: Humanoid Auto-Rigging, GPU LBS & BVH Motion Retargeting

**Status:** ready-for-agent

- [ ] Uploading on `/join` opens an interactive preview stage instead of publishing immediately to `/stage`
- [ ] Preview controls support **Character** name entry, 90-degree rotation, cutout sensitivity adjustment, **Humanoid Rig** / **Wobble Rig** toggle, and touch/mouse dragging of joint handles
- [ ] Server re-process endpoint updates mask, mesh, and weights from the cached **Drawing** on disk without requiring the phone to re-upload the image
- [ ] Browser `localStorage` tracks the **Player**'s previously committed **Character**, allowing in-place updates (propagating live to `/stage` via WebSocket) as well as creating a fresh **Character**
- [ ] Playwright mobile-viewport tests verify preview tweaks, joint nudging, and in-place **Character** updates
