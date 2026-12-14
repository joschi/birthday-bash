---
name: implement
description: "Implement a piece of work based on a spec or set of tickets."
disable-model-invocation: true
---

Implement the work described by the user in the spec or tickets.

If the user passes a ticket reference, fetch it (and its spec, if any) from the issue tracker and state its title before starting. If the reference is ambiguous, ask.

Call the Skill tool with "tdd" where possible, at pre-agreed seams. Before the first implementation commit, run an automated test for each ticket example at an agreed seam. Reuse tests that already cover an example. Record examples that need manual verification.

Run typechecking regularly, single test files regularly, and the full test suite once at the end.

Once done, commit your work to the current branch.

Then call the Skill tool with "code-review" to review the work. Commit any fixes on top.

After review, update the ticket checklist and status. Record the implementation commits, verification results, and any open checks in the tracker. Mark the ticket resolved when its acceptance checks pass or the user accepts them by assumption. Record each assumption and commit local tracker updates.
