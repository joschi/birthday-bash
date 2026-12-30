# Put Stage roster rules in one module

Status: resolved

## What to build

- Give the Stage roster module control of capacity, order, replacement, and
  Host spotlight validity. Use it for Host actions and Character publication
  within their existing transactions.
- Preserve the rules in [Dynamic Stage layout and travel](09-dynamic-stage-layout.md).
  Keep the database schema and HTTP and WebSocket responses.
- Keep publication and asset cleanup in their existing modules. Send room
  updates after a successful commit.

## Acceptance checks

- [x] With ten Characters on Stage, the next publication goes Backstage.
  An attempt to bring a Character on Stage without a replacement returns
  a conflict. After a departure, close the gap and add at the end.
- [x] Replace a Character and keep its Stage position. A retry succeeds
  when the outgoing Character is Backstage. A request to replace another
  Character while both are on Stage returns a conflict. If the second
  position update fails, the transaction restores the outgoing Character.
- [x] When a spotlighted Character leaves the Stage, clear the spotlight
  in the same transaction. Keep a spotlight on a Character who stays.
- [x] Run the existing HTTP and WebSocket tests for publication, restart,
  retries, and room updates. A replacement Drawing keeps its Character's
  assignment. A publication retry reports the current Stage position.

## Comments

- Commit `5f08f8a` puts roster rules in one module. Commit `cd49f84`
  names the position compaction step and checks where a Character joins
  after a departure.
- The Host clears an invalid spotlight before commit. This check also
  applies to Host actions that change other room settings.
- `make check-fast` passed, including five direct SQLite tests and 24
  server tests. All 26 Chromium tests passed with two workers. The
  ten-Character load test and mobile WebKit passed.
- All five direct SQLite tests and all 24 server tests passed again
  after review.
