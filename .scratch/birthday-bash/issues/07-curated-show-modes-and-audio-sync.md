# 07: Curated Show Modes & Audio Sync

**What to build:** Deliver the three curated **Show Modes** controlled from `/host` and rendered on `/stage` with Web Audio playback (Chromecast tab-cast ready): *Dance Party* (staggered 10-**Character** formation, BPM-synced `.bvh` dances, reactive stage lighting), *Birthday Bash* (persisted Birthday Name and optional age banner editable in `/host`, cake/candle props, confetti particles, and *Happy Birthday* instrumental), and *Rhyme Theater* (curtains, spotlight turn-taking, synchronized lyric/rhyme captions, and audio-reactive bounce behind a decoupled `PerformanceTrack` hook for future Phase 4 voice/TTS). New **Characters** arriving mid-show join smoothly with an entrance pop without restarting active music or timelines.

**Blocked by:** 04: Humanoid Auto-Rigging, GPU LBS & BVH Motion Retargeting, 06: PIN-Gated Host Console, 10-Slot Stage / Backstage Roster & Overlays

**Status:** ready-for-human

- [x] `/host` can switch between *Dance Party*, *Birthday Bash*, and *Rhyme Theater*, choose tracks/backdrops, play/pause, and edit persisted Birthday Name and age
- [x] The server includes `track_playing` in the room snapshot and broadcasts its value after the Host starts or pauses playback. A Stage that connects during playback receives the active state in its first snapshot.
- [x] `/stage` plays local `.ogg` tracks via Web Audio synchronized with `.bvh` choreography and **Wobble Rig** beat bounce.
- [ ] Cast the Chrome Stage tab to a Chromecast receiver. Verify that the TV plays the Stage audio and video together.
- [x] *Birthday Bash* renders a personalized birthday banner, cake/candle props, and confetti; *Rhyme Theater* runs spotlight turn-taking with synchronized captions via a decoupled `PerformanceTrack` cue abstraction
- [x] **Characters** arriving mid-show join an open **Stage** slot with a brief entrance animation without interrupting or restarting current music playback
- [x] Playwright verification confirms **Show Mode** switching, Birthday Name persistence, mid-show **Character** arrival, and clean WebGL rendering across all three modes
- [x] A Playwright test starts and pauses a track from `/host`. It verifies that the real server messages switch a Humanoid Rig between dance and lobby motion on `/stage`.

## Comments

Implementation commits on `main`.

- `6a3abc643ec10d5b343c546cd25423137d77f9c7` adds Show Modes and synchronized Stage audio.
- `ca0176d2cb916520b84c352790cfe7e37310afb6` keeps spotlight turns in order when Characters join.

### Verification

- `make check` passed. It ran 18 Rust tests and 13 Chromium tests. Two tests that use the trained pose model run separately.
- The mobile WebKit regression test passed.
- HTTP and WebSocket tests check saved show settings across a restart and playback state in live and initial Stage snapshots.
- Chromium checks three Show Modes with ten Characters, birthday settings, synchronized captions and spotlight turns, the entrance animation with continuous playback, and the change between dance and lobby motion.
- Open manual check. Cast the Chrome Stage tab to a Chromecast receiver. Verify that the TV plays the Stage audio and video together. The local Chromium checks passed.

A Show Mode change selects its default track and backdrop. If playback is active, the new track starts at the beginning. Pause and play resume the same track at its saved position.

### Standards review

Base commit `f33bf2271df47a7f82259efc1316504663550582`. No documented violations. The review found three possible code smells. Cue selection now lives with the track definitions. The WebSocket tests share a room snapshot reader. The SQLite commands retain their playback updates within each transaction.

### Spec review

The review found two gaps. The spotlight could repeat a turn after a Character entered a lower slot. The browser test lacked an entrance motion check. The follow-up commit fixes the turn order and checks both cases. Chromecast output remains a manual check.
