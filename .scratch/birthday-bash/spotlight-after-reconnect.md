# Spotlight after reconnect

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
| B is selected in A, B, C. Two identical reconnect snapshots show D, C before the Stage selects again. Both Rigs are ready. | C |
| B is selected in A, B, C. A reconnect snapshot shows D, C. Both Rigs load on the same cue. | Hidden while loading, then C |
| B is selected in A, B. A reconnect snapshot shows A, D, then another shows X, D before either Rig is ready. Both Rigs load on the same cue. | Hidden while loading, then X |
