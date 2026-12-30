# Issue tracker: Local Markdown

Issues and specs for this repo live as markdown files in `.scratch/`.

## Conventions

- One feature per directory: `.scratch/<feature-slug>/`
- The spec is `.scratch/<feature-slug>/spec.md`
- Implementation issues are one file per ticket at `.scratch/<feature-slug>/issues/<NN>-<slug>.md`, numbered from `01`, never a single combined tickets file
- Triage state is recorded as a `Status:` line near the top of each issue file (see `triage-labels.md` for the role strings)
- Comments and conversation history append to the bottom of the file under a `## Comments` heading
- For vision tickets, specify representative inputs and expected results. Include accepted and rejected inputs or fallback results as applicable.
- For Rig selection, include a Drawing with confident face and torso keypoints and low limb confidence. For limb weights, include a Drawing with touching limbs and state which joints can move each layer.
- Give automated checks and manual hardware checks separate checklist items. Before implementation starts, record the owner or test location, equipment, and expected result for each hardware check. Keep its result pending until someone runs the check on that equipment.

## Timing and load tickets

Name the client interface, the expected result, and the events that must overlap. For example, start ten HTTP uploads. After the first preview succeeds, change Host playback. Require the Stage to receive the WebSocket update within one second and before the last preview completes.

For active playback, name a visible cue that confirms the Show Mode is running. Check that all expected Characters stay visible while they move.

For live Stage changes, specify the event order and what the viewer sees after each event. Use these examples for the cases that apply to the ticket.

- Replace a Character and hold the incoming Rig download. The outgoing Character stays in place. Release the download and check that both Characters start to travel together.
- Hold a new Character's Rig download. Add Characters until its destination moves to the other side of the Stage. Release the download and check that it enters from the side nearest its new destination.
- In Rhyme Theater, put the spotlight on C in the order A, B, C, D, E. Send A Backstage, then send C Backstage during the same cue. Check that the spotlight goes to D and playback continues.

## CI build changes

After you commit a change to the Makefile or CI build steps, run `scripts/check-clean.sh` before you push. It runs `make check-fast` on a temporary copy of `HEAD` with no generated frontend. Pass a revision to check a different tree.

## Browser tests

Run `npm --prefix web run test:stage-travel` for direct tests of Stage travel,
`npm --prefix web run test:spotlight-selection` for Spotlight selection, and
`npm --prefix web run test:rig-motion` for Rig motion. These tests
need only the installed web dependencies.

When a change affects Stage roster order or Spotlight selection, test the
same roster changes as separate live updates and as one reconnect snapshot.
Check which Character receives the Spotlight at the current cue and the next
cue. See the [Spotlight selection tests](../../web/tests/spotlight-selection.spec.ts).

**Spotlight after reconnect**

Live updates give the Stage the order of roster changes. A ready replacement
can take the current turn when it takes the selected Character's slot.

A reconnect snapshot gives the Stage the current roster and can omit the order
of changes. Keep the current automatic selection if the Character is still
eligible and the cue is unchanged. If that Character has left and the snapshot
cannot identify its replacement, find the first Character that followed it
in the old roster and is still in the current roster. Start the search at that
Character's current slot. Select the first eligible Character in current
Stage roster order and wrap to the start as needed.
If none of the Characters that followed the old selection remain, start at
the beginning of the current roster. If no Character is eligible, keep the
Spotlight hidden and keep the search position while the cue is unchanged.

Use these expected results for direct tests:

| Start and change | Expected Spotlight selection |
| --- | --- |
| B is selected in A, B, C. Live updates show D replace A, then B leaves. | C |
| B is selected in A, B, C. Live updates show A leave, then ready D replaces B. | D |
| B is selected in A, B, C. A reconnect snapshot shows D, C after either history. Both Rigs are ready. | C |
| C is selected in A, B, C, D, E. A reconnect snapshot shows B, X, E. All three Rigs are ready. | E |
| B is selected in A, B, C, E. A reconnect snapshot shows D, C, E. C is still loading and D and E are ready. | E |
| B is selected in A, B. A reconnect snapshot shows A, D. Both Rigs are ready. | A |
| B is selected in A, B, C. A reconnect snapshot shows D, C. Neither Rig is ready. | Hidden |

Before the first local browser test, run `npm --prefix web run check:browsers` with permission to launch browsers. If a browser is missing, run `npm --prefix web run install:browsers`.

Finish local builds, including Linux builds under emulation, before running browser tests.

Run each new test by file before implementing its behavior. Confirm that the server starts, the fixture loads, and the test fails at the assertion for the requested behavior.

For Stage motion, use the [Show Modes test](../../web/tests/show-modes.spec.ts) as the example. Reuse a Drawing that the test server accepts, check the upload result, and measure the rendered motion. For a pose change, compare the rendered shape independently of vertical bounce.

After focused web tests pass, run `npm --prefix web run typecheck` and
`npm --prefix web run lint` before the browser suite. The direct Playwright
tests can pass even when TypeScript reports an error.

Run `npm --prefix web run test:stage-layout` after a change to Stage placement
or Spotlight selection. The command builds the app and runs Stage browser
tests. The stick-figure test runs when the trained pose model is available.
Allow Playwright to bind to `127.0.0.1` and launch Chromium. If the build
succeeded and the sandbox blocked the tests, reuse the build with the required
permissions:

```sh
npm --prefix web run --ignore-scripts test:e2e -- --workers=2 \
  stage-layout.spec.ts show-modes.spec.ts four-leg-rig.spec.ts \
  winged-rig.spec.ts stick-figure-dance.spec.ts
```

For Stage placement checks, select the WebGL sample area from the Character's
current position. Measure the rendered Character during travel, then check
that the nameplate and spotlight follow it.

For the stick-figure regression, run `npm --prefix web run test:stick-figure` from the repo root. This command and the focused CI run for `stick-figure-dance.spec.ts` require a trained model. Set `BIRTHDAY_BASH_POSE_MODEL` to use a different model file. See [model preparation](../../scripts/pose/README.md).

To record a comparison, add `-- --compare REVISION` and use the commit before the fix as `REVISION`. This mode requires FFmpeg with `libx264`. It builds the baseline and current checkout in separate Cargo target directories and starts both captures at beat zero. Find `before.mp4`, `after.mp4`, and `builds.json` in the output directory shown by the command. The manifest records the revisions and the executable and model checksums.

For tests that change the Stage roster or playback, import the [Stage fixture](../../web/tests/fixtures/stage.mjs) to start each test with an empty roster and default playback. After the first such test passes on the integration branch, run the full Chromium suite.

After an edit that refreshes a preview, wait for the preview update to succeed. Check that the form is ready before you submit it. See the [joint update test](../../web/tests/stage-smoke.spec.ts).

## Preview compatibility

When a ticket changes a preview request field or the default action, test both cases:

- Send the request an older page would send. Omit the new field and check that a replacement Drawing still uses the previous fitting behavior. See the [preview API tests](../../tests/server_skeleton.rs).
- After creating a new Character, wait for the form to be ready and send it again. Check that **Update My Character** is selected and that the Character ID and Stage slot stay the same. See the [joint update test](../../web/tests/stage-smoke.spec.ts).

## Browser failures

`make check` and `make e2e` use the dot reporter for the full Chromium and Stage load suites. If Playwright writes an `error-context.md` under `web/test-results/`, read it first. Use the terminal assertion diff for more detail.

If a local Stage smoke test times out while Chromium runs tests in parallel, retry the suite with `npm --prefix web run test:e2e -- --workers=2 --reporter=dot`.

For a failure on the Ubuntu runner, open **Actions → CI** on GitHub. Select **Run workflow**, choose the branch, and enter a filename such as `stage-smoke.spec.ts`. If a test fails, download `playwright-failures` from the run. Read `error-context.md`, then open `trace.zip` with `playwright show-trace` if you need more detail.

## Persistence tickets

When a change writes to SQLite and disk, give the initial state, action, and expected result for a restart, a retry after partial failure, and concurrent requests that affect the same record. For example, publish a Character, update it twice, expire its preview, restart the server, and delete the Character. The Character must be absent from the roster, and files for all three versions must be gone.

Run the examples through the HTTP and WebSocket tests that apply before the first implementation commit.

For Stage roster changes, run these commands from the repo root:

1. If `web/dist` is missing, run `make build-web` after you install the web
   dependencies. Rust embeds the frontend from that directory.
2. Run `cargo test --lib stage_roster::tests` for direct SQLite checks of
   capacity, order, replacement, rollback, and spotlight cleanup.
3. Run `cargo test --test server_skeleton` with permission to open local
   sockets. This checks publication, retries, restart, and WebSocket updates.

## When a skill says "publish to the issue tracker"

Create a new file under `.scratch/<feature-slug>/` (creating the directory if needed).

## When a skill says "fetch the relevant ticket"

Read the file at the referenced path. The user will normally pass the path or the issue number directly.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a file with one **child** file per ticket.

- **Map**: `.scratch/<effort>/map.md` (the Notes / Decisions-so-far / Fog body).
- **Child ticket**: `.scratch/<effort>/issues/NN-<slug>.md`, numbered from `01`, with the question in the body. A `Type:` line records the ticket type (`research`/`prototype`/`grilling`/`task`); a `Status:` line records `claimed`/`resolved`.
- **Blocking**: a `Blocked by: NN, NN` line near the top. A ticket is unblocked when every file it lists is `resolved`.
- **Frontier**: scan `.scratch/<effort>/issues/` for files that are open, unblocked, and unclaimed; first by number wins.
- **Claim**: set `Status: claimed` and save before any work.
- **Resolve**: append the answer under an `## Answer` heading, set `Status: resolved`, then add a context pointer (gist + link) under the `## Decisions so far` heading in `map.md`.
