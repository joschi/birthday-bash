# Dynamic Stage layout and travel

Status: ready-for-agent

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

- [ ] The HTTP and WebSocket roster preserves order on departure, replacement,
  return, and restart. An 11th **Character** goes **Backstage**.
- [ ] The Host Console shows the count and replaces a **Character** by name.
- [ ] The Chromium **Stage** centers sparse and full rows, redirects a move,
  keeps the spotlight with the **Character**, and snaps to the roster on
  reconnect. A replacement and the outgoing **Character** travel together.
- [ ] The Show Modes browser test keeps audio and cues running during roster
  changes.
- [ ] On Apple silicon, inspect a walk, flight, glide, and slide on the Stage.
