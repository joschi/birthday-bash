# Put Stage roster rules in one module

Status: ready-for-agent

## What to build

- Give the Stage roster module control of capacity, order, replacement, and
  Host spotlight validity. Use it for Host actions and Character publication
  within their existing transactions.
- Preserve the rules in [Dynamic Stage layout and travel](09-dynamic-stage-layout.md).
  Keep the database schema and HTTP and WebSocket responses.
- Keep publication and asset cleanup in their existing modules. Send room
  updates after a successful commit.

## Acceptance checks

- [ ] With ten Characters on Stage, the next publication goes Backstage.
  An attempt to bring a Character on Stage without a replacement returns
  a conflict. After a departure, close the gap and add at the end.
- [ ] Replace a Character and keep its Stage position. A retry succeeds
  when the outgoing Character is Backstage. A request to replace another
  Character while both are on Stage returns a conflict. If the second
  position update fails, the transaction restores the outgoing Character.
- [ ] When a spotlighted Character leaves the Stage, clear the spotlight
  in the same transaction. Keep a spotlight on a Character who stays.
- [ ] Run the existing HTTP and WebSocket tests for publication, restart,
  retries, and room updates. A replacement Drawing keeps its Character's
  assignment. A publication retry reports the current Stage position.

## Comments
