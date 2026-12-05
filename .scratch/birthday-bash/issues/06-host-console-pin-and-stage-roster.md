# 06: PIN-Gated Host Console, 10-Slot Stage / Backstage Roster & Overlays

**What to build:** Enforce the 10-slot **Stage** capacity—routing 11th and later **Characters** cleanly to **Backstage**—and build the `/host` Director console gated by the startup 4-digit PIN (or accessible directly when `--no-pin` is passed). From `/host`, the **Host** can inspect all **Stage** and **Backstage** **Characters**, swap anyone onto or off the **Stage**, spotlight a **Character**, run **"Clear Stage"** (moving all **Characters** **Backstage**), delete unwanted **Characters** from SQLite and disk, and toggle `/stage` nameplates and the QR join overlay in real time.

**Blocked by:** 03: Tracer Bullet Upload-to-Stage — Camera Upload, Shadow Cutout, Wobble Rig & Persistence

**Status:** ready-for-agent

- [ ] `/host` requires the startup-printed 4-digit PIN to issue a session token and mutate state (unless `--no-pin` is enabled)
- [ ] **Stage** enforces a maximum of 10 active slots; additional committed **Characters** are persisted **Backstage** rather than evicting active performers
- [ ] **Host** can swap **Characters** between **Stage** and **Backstage**, spotlight a **Character**, Clear Stage, Delete a **Character** (removing SQLite rows and disk files), and toggle `/stage` nameplates and QR overlay with live WebSocket updates
- [ ] HTTP/WebSocket and Playwright tests verify PIN rejection/acceptance, 11th-**Character** **Backstage** routing, swaps, Clear Stage, and persistent deletions
