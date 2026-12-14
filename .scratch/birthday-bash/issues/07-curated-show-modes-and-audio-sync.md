# 07: Curated Show Modes & Audio Sync

**What to build:** Deliver the three curated **Show Modes** controlled from `/host` and rendered on `/stage` with Web Audio playback (Chromecast tab-cast ready): *Dance Party* (staggered 10-**Character** formation, BPM-synced `.bvh` dances, reactive stage lighting), *Birthday Bash* (persisted Birthday Name and optional age banner editable in `/host`, cake/candle props, confetti particles, and *Happy Birthday* instrumental), and *Rhyme Theater* (curtains, spotlight turn-taking, synchronized lyric/rhyme captions, and audio-reactive bounce behind a decoupled `PerformanceTrack` hook for future Phase 4 voice/TTS). New **Characters** arriving mid-show join smoothly with an entrance pop without restarting active music or timelines.

**Blocked by:** 04: Humanoid Auto-Rigging, GPU LBS & BVH Motion Retargeting, 06: PIN-Gated Host Console, 10-Slot Stage / Backstage Roster & Overlays

**Status:** ready-for-agent

- [ ] `/host` can switch between *Dance Party*, *Birthday Bash*, and *Rhyme Theater*, choose tracks/backdrops, play/pause, and edit persisted Birthday Name and age
- [ ] The server includes `track_playing` in the room snapshot and broadcasts its value after the Host starts or pauses playback. A Stage that connects during playback receives the active state in its first snapshot.
- [ ] `/stage` plays local `.ogg` tracks via Web Audio synchronized with `.bvh` choreography (and **Wobble Rig** beat bounce) so Chrome tab casting streams video and audio together
- [ ] *Birthday Bash* renders a personalized birthday banner, cake/candle props, and confetti; *Rhyme Theater* runs spotlight turn-taking with synchronized captions via a decoupled `PerformanceTrack` cue abstraction
- [ ] **Characters** arriving mid-show join an open **Stage** slot with a brief entrance animation without interrupting or restarting current music playback
- [ ] Playwright verification confirms **Show Mode** switching, Birthday Name persistence, mid-show **Character** arrival, and clean WebGL rendering across all three modes
- [ ] A Playwright test starts and pauses a track from `/host`. It verifies that the real server messages switch a Humanoid Rig between dance and lobby motion on `/stage`.
