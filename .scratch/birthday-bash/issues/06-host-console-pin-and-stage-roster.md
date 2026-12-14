# 06: PIN-Gated Host Console, 10-Slot Stage / Backstage Roster & Overlays

**What to build:** Enforce the 10-slot **Stage** capacity—routing 11th and later **Characters** cleanly to **Backstage**—and build the `/host` Director console gated by the startup 4-digit PIN (or accessible directly when `--no-pin` is passed). From `/host`, the **Host** can inspect all **Stage** and **Backstage** **Characters**, swap anyone onto or off the **Stage**, spotlight a **Character**, run **"Clear Stage"** (moving all **Characters** **Backstage**), delete unwanted **Characters** from SQLite and disk, and toggle `/stage` nameplates and the QR join overlay in real time.

**Blocked by:** 03: Tracer Bullet Upload-to-Stage — Camera Upload, Shadow Cutout, Wobble Rig & Persistence

**Status:** resolved

- [x] `/host` requires the startup-printed 4-digit PIN to issue a session token and mutate state (unless `--no-pin` is enabled)
- [x] **Stage** enforces a maximum of 10 active slots; additional committed **Characters** are persisted **Backstage** rather than evicting active performers
- [x] **Host** can swap **Characters** between **Stage** and **Backstage**, spotlight a **Character**, Clear Stage, Delete a **Character** (removing SQLite rows and disk files), and toggle `/stage` nameplates and QR overlay with live WebSocket updates
- [x] HTTP/WebSocket and Playwright tests verify PIN rejection/acceptance, 11th-**Character** **Backstage** routing, swaps, Clear Stage, and persistent deletions

## Comments

Implementation commits on `main`.

- `18424c4845324dc1d6385ecfa407465145901f0f` — Add the Host Console and Stage roster controls
- `3d8b367d9cfb0b2b07e4b69e0ae780adbd633330` — Keep Character deletion and Stage changes consistent

### Verification

- `make check` passed. The suite passed 16 Rust tests and 12 Chromium tests. Two tests that use the trained pose model are outside this ticket and run separately.
- The mobile WebKit regression test passed.
- HTTP and WebSocket tests cover PIN access, the 11th Character, swaps, Clear Stage, spotlight, overlays, and persistent deletion. The tests also cover expired previews, file removal retries, and upload retries after a Stage move.
- No open ticket checks. Deleting a Character removes its published assets. Preview drafts have their own expiration rule.

### Standards review

Base commit `d72a32371f6fb728d833feab7e5c435f286d8702`. No documented violations. Five findings covered asset IDs in URLs, repeated commit and broadcast code, PIN attempt field names, renderer parameters, and repeated Stage capacity values. The fix records file ownership, centralizes room updates, names the PIN attempt fields, passes the room state to the renderer, and shares the browser capacity value.

### Spec review

Four findings. A restart could lose records for old published assets. A failed disk removal could not be retried for the same Character. A competing Stage move could make a swap report success early. An upload retry could report an old Stage slot. The follow-up commit fixes these cases and adds regression tests. The deletion issue had the most impact.
