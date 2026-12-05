# 01: Walking Skeleton — Server, Embedded SPA, LAN QR & Stage Shell

**What to build:** Starting the single Rust server binary initializes local SQLite persistence, detects the machine's LAN IPv4 address, prints the `/join` URL and a 4-digit **Host** PIN (bypassable with a no-PIN CLI flag), and serves an embedded TypeScript/Vite SPA across `/join`, `/stage`, and `/host`. Opening `/stage` in Chrome displays a `Three.js` WebGL2 scene behind a one-click audio-unlock overlay along with a corner QR code pointing to `/join` and live WebSocket connection status, wired through the injectable `PoseDetector` app constructor seam.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Server starts cleanly with embedded SQLite and zero external Python/Node runtime dependencies, printing LAN `/join` URL and 4-digit **Host** PIN on startup
- [ ] `/join`, `/stage`, and `/host` routes load from embedded frontend assets over plain HTTP
- [ ] `/stage` renders an `OrthographicCamera` `Three.js` WebGL2 viewport, shows a one-click audio-unlock overlay on load, and displays an SVG QR code for the detected LAN `/join` URL
- [ ] WebSocket clients on `/stage` receive initial room state on connect and survive server restarts with persisted SQLite settings intact
- [ ] Server exposes a `PoseDetector` seam with a deterministic `StubPoseDetector` for tests, passing HTTP/WebSocket integration tests and a Playwright smoke check with zero console or WebGL errors
