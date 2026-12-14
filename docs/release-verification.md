# Release verification

Record the archive SHA-256, machine, OS and browser versions, results, and date for each run.

## Upload and Stage load

1. On Linux x86_64 (AMD Ryzen 7 5825U) and macOS arm64 (Apple M1), run `make check-pose` with the release pose model. The real-model load test sends ten concurrent preview requests for five humanoid and five non-humanoid Drawings. It requires a Host playback update on the live Stage WebSocket within one second during the upload batch. Each preview must succeed, and publishing the ten Characters must fill slots 0 through 9. Record the preview times and WebSocket latency.
2. Run `npm --prefix web run test:stage-load`. The test checks ten visible, moving Characters with both Rig types in all three active Show Modes. It checks for WebGL errors, lost contexts, and browser errors.
3. On each target machine, use a display with a refresh rate of at least 60 Hz. Enable Chrome hardware acceleration and keep the Stage window visible. Run `BIRTHDAY_BASH_CHROME_PERF=1 npm --prefix web run test:stage-load`. Record the average frame rate and 95th-percentile frame interval for each mode at 1920 × 1080. The test allows an average of at least 55 FPS and a 95th-percentile interval of at most 25 ms for a nominal 60 FPS target.
4. Repeat the show with a Chromecast receiver connected to a 1080p TV. Cast the `/stage` tab from Chrome with ten Characters. In each Show Mode, check that motion is smooth and that audio stays synchronized with the dance, beat bounce, or lyric cues. Record the TV and receiver models and any visible pauses or audio delay. Keep the receiver test separate from the local frame measurements.

## Browser smoke checklist

Use the release server's LAN address over HTTP and a fresh browser session on each device. Use the startup PIN.

- **Join.** Open `/join` from the QR code. On phones and tablets, take a picture with the native camera picker. On desktop, select a Drawing from disk. On iPhone and iPad, also select a HEIC Drawing from Photos. Check that the cutout preview loads, rotate it once, publish it with a name, and confirm the name appears on Stage or Backstage.
- **Host.** Open `/host`, enter the PIN, and find the published Character. Move it Backstage and back to the Stage. Select a Show Mode and start and pause the track.
- **Stage.** Open `/stage` and select **Start Stage & Audio**. Check the QR code, Character motion, sound, and the Show Mode change from `/host`. On desktop Chrome, also cast the Stage tab and check the TV output.

| Equipment | Browser | `/join` | `/host` | `/stage` | Cast |
| --- | --- | --- | --- | --- | --- |
| iPhone with camera and a HEIC Drawing | iOS Safari | Pending | Pending | Pending | — |
| iPad with camera and a HEIC Drawing | iPad Safari | Pending | Pending | Pending | — |
| Android phone with camera | Android Chrome | Pending | Pending | Pending | — |
| macOS computer with Chromecast and TV | macOS Chrome | Pending | Pending | Pending | Pending |
| Windows computer with Chromecast and TV | Windows Chrome | Pending | Pending | Pending | Pending |
