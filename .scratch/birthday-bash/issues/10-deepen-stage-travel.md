# Move Character movement rules into the Stage travel module

Status: ready-for-agent

## What to build

- Give the Stage travel module control of placement, entrances, exits, and
  replacements. The renderer supplies roster updates, time, and Rig load
  results. It loads and draws Characters and controls nameplates and spotlight
  turns.
- Preserve the visible behavior in [Dynamic Stage layout and travel](09-dynamic-stage-layout.md).

## Acceptance checks

- [ ] At the Stage travel interface, delay the replacement Rig load. Check that
  the outgoing Character stays in place. Report a successful load and check
  that both Characters start to move on the next frame.
- [ ] At the same interface, report that a replacement Rig failed to load and
  check that the outgoing Character leaves.
- [ ] Change the roster during travel and check that the new move starts at the
  last displayed position. Check that the first roster after reconnect sets
  the current positions immediately.
- [ ] Run the existing Stage browser checks for rendered Characters,
  nameplates, spotlight, and Show Modes.

## Comments
