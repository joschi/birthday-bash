# Dynamic Stage layout and travel

Status: resolved

## What to build

- Give each **Character** on **Stage** a position. Use one centered row for one
  to five **Characters**. Use two centered, staggered rows for six to ten.
  Put the extra **Character** in front when the count is odd.
- Save the **Stage** order across restarts. Add new **Characters** at the end,
  close gaps after removal, and give a replacement the outgoing **Character**'s
  place. When ten are on **Stage**, save new **Characters** **Backstage**.
  Show the **Host** the count and replacement names.
- Use a walk for Humanoid and Four-Leg Rigs, flight or glide for Winged Rigs,
  and a slide with sway for Wobble Rigs. Use this motion to enter, exit, and
  change positions. Enter and exit from the nearest side. Keep travel active
  even when the display browser requests reduced motion.
- Start both moves together for a live replacement. The outgoing **Character**
  can remain visible during the entrance. If the roster changes during travel,
  start the new path from the current position. If the **Stage** opens or
  reconnects, show the current positions immediately.
- Continue playback and cues during travel. Use **Stage** order for Rhyme
  Theater turns. Keep nameplates and the spotlight with their **Characters**.

## Acceptance checks

- [x] The HTTP and WebSocket roster preserves order on departure, replacement,
  return, and restart. An 11th **Character** goes **Backstage**.
- [x] The Host Console shows the count and replaces a **Character** by name.
- [x] The Chromium **Stage** centers sparse and full rows, redirects a move,
  keeps the spotlight with the **Character**, and snaps to the roster on
  reconnect. A replacement and the outgoing **Character** travel together.
- [x] The Show Modes browser test keeps audio and cues running during roster
  changes.
- [x] Inspect Chromium captures on the local Apple M1 Pro. Confirm that the
  Humanoid and Four-Leg Rigs step while they move, the Winged Rigs lift and move
  their wings or flippers, and the Wobble Rig tilts as it slides.

## Comments

- Implemented in `5a27b36`. Review fixes are in `d15499e`.
- `make check-fast`, all 17 Chromium tests, the ten-Character load test, and
  the mobile WebKit test passed. The focused Stage and Host tests passed after
  the QR code moved to the upper-right corner to keep it clear of Characters.
- Chromium captures on Apple silicon showed the Humanoid and Four-Leg Rigs
  stepping as they moved, both Winged Rigs lifting and moving their wings or
  flippers, and the Wobble Rig tilting as it slid off Stage.
- After review, Chromium checks passed for a delayed replacement, an entrance
  that changes sides while its Rig loads, a spotlight handoff after departures,
  and distinct replacement labels for Characters with the same name.
