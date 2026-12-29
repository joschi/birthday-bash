# Move Character movement rules into the Stage travel module

Status: resolved

## What to build

- Give the Stage travel module control of placement, entrances, exits, and
  replacements. The renderer supplies roster updates, time, and Rig load
  results. It loads and draws Characters and controls nameplates and spotlight
  turns.
- Preserve the visible behavior in [Dynamic Stage layout and travel](09-dynamic-stage-layout.md).

## Acceptance checks

- [x] At the Stage travel interface, delay the replacement Rig load. Check that
  the outgoing Character stays in place. Report a successful load and check
  that both Characters start to move on the next frame.
- [x] At the same interface, report that a replacement Rig failed to load and
  check that the outgoing Character leaves.
- [x] Change the roster during travel and check that the new move starts at the
  last displayed position. Check that the first roster after reconnect sets
  the current positions immediately.
- [x] Run the existing Stage browser checks for rendered Characters,
  nameplates, spotlight, and Show Modes.

## Comments

- Commit `5cc49d7` moves the travel rules. Commit `f625b21` names the roster
  update types and Rig load results, makes placement data read-only, and
  checks the first frame of replacement travel.
- `make check-fast` passed. The full Chromium suite passed with two workers
  (21 tests, including the four direct Stage travel tests). The ten-Character
  load test and mobile WebKit test passed.
- The first focused Chromium run reached the layout test timeout with four
  workers. All five focused tests passed with two workers.
