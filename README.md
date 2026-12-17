# Offensive Front

A territorial strategy game about growing a population, managing an economy and competing for control of the Shattered Isles.

- [Play the browser edition](https://game.bergsmaservers.win/) — the same 3D Rust campaign compiled to WebAssembly, with solo campaigns and private online rooms. Use a WebGL-capable browser, mouse and keyboard. Click or press a key to enable audio. Reloading ends the campaign.
- [Download for Windows or Linux](https://github.com/Burger-tech/offensive-front/releases/latest) — extract the ZIP and run `OffensiveFront.exe`, or unpack the x86-64 Linux tarball and run `./offensive-front`.
- [Desktop guide](desktop/README.md) — 3D campaigns, experimental eras, player-drawn roads and LAN play.

## Campaign saves

Solo campaigns autosave every three campaign minutes. Use **Escape → Save campaign** before closing the game to keep more recent progress. Choose **Resume campaign** on the welcome screen or **Escape → Load campaign** in solo play. Press **Space** to continue.

Manual saves and autosaves share one checkpoint per desktop user or browser profile. Browser saves use local storage on this site; clearing site data removes them. Hosts can save manually, but guests cannot. Loading always starts a paused solo game, not a restored multiplayer room.

## Campaign maps

The 3D game starts on **Shattered Isles**. Click **Map** on the welcome screen to cycle through **Archipelago**, **Continents** and **Pangaea**. Click **Seed** to replace the number (0–4294967295), or **Random** to roll one. Use the same preset and seed to replay a layout; bot decisions can still vary. The host chooses for everyone, including late joiners.

## Online cross-play

Browser and desktop players using the same map protocol can host and join the same rooms. Older builds cannot join; update both games if either reports a version mismatch or an older client reports a closed room. On desktop use **Online & LAN multiplayer** and paste a code or invitation with Ctrl+V. Choose **Host LAN** only for desktop-only local matches.


1. Host: choose your campaign settings, select **Online multiplayer → Host online room**, and share the 12-digit code privately or use **Copy invite**. Invitation links fill in the code but do not connect until you confirm. You can also host an existing solo campaign.
2. Friends: open the same site, select **Online multiplayer**, type the code and press **Join match**. The host assigns an available nation. Up to 14 people (including the host) can play; AI fills vacant seats.
3. Host: check the roster, select **Back to map**, then press **Space** to start. Only the host controls the clock. Keep the host tab active: background tabs can be throttled. If a guest disconnects, AI takes over while the host reserves the nation for **30 seconds**. Rejoin with the same code from the same browser tab or desktop process. Reloading works if session storage is available. Both players need updated builds for reservation.

**If the online host drops:** first check whether the host is still playing. For a lost guest connection, choose **Join match** again. If the host really left, the lowest-numbered updated guest in the last roster can choose **Recover as host**. This reopens the same code from that guest’s latest snapshot, paused. Other guests choose **Join match** with the original code within 30 seconds of reopening. Press Space to resume. PeerJS may take time to release the code; retry if busy. Recovery requires the nominated guest to keep the game open and signaling to be available. There is no automatic failover or persistent save.

Rooms use PeerJS Cloud for signaling and WebRTC data channels for game traffic. Connection setup may use third-party STUN/TURN services. Only play with trusted friends: peers can learn network addresses, the host controls the simulation, and anyone with the code can join. Restrictive networks or service outages can prevent connection. Online rooms are separate from native TCP LAN matches. Solo play does not open a room.

Ctrl+click the map to share a 12-second rally beacon with everyone. Press F3 for FPS and F2 to change graphics mode. Performance mode activates automatically after sustained low FPS.

**Room chat:** Press **Enter** on the map for presets, an attack target or a short public message. The host limits each seat to one message every two seconds and 48 printable ASCII characters. Use the arrows beside **Mute** to silence a realm locally. Use updated builds on both ends for chat and resignation.

**Resign or watch:** In a solo campaign or room, choose **Escape → Resign** and confirm to hand your realm permanently to the AI. After resignation or losing your capital, spectate all realms with the free camera. **Leave match** returns to the title screen. A spectating host still controls the clock and must stay connected to keep the room open.

## Develop the 3D client

Run these commands from the repository root with stable Rust and a native C toolchain. Linux requires X11 or XWayland and OpenGL; audio uses ALSA if available.

```sh
cargo run --release --locked --manifest-path desktop/Cargo.toml
cargo test --release --locked
cargo test --release --locked --manifest-path desktop/Cargo.toml
```

The root library tests the simulation on the base map. The desktop crate compiles the same `src/game.rs` against its expanded geography, generated by `desktop/build.rs`. The base map and capitals are checked in; run `node bake.mjs` only to regenerate them.

For the browser build, install Node.js 24 and npm, then run:

```sh
rustup target add wasm32-unknown-unknown
npm ci
npm run build:pages
python3 -m http.server 8000 --bind 127.0.0.1 --directory pages-dist
```

Open http://127.0.0.1:8000/ in a WebGL-capable browser. The static server is only for local play; the tests serve their own files. After building, run `npx playwright install chromium`, `node check-pages.mjs` and `node check-rooms.mjs`. The room test uses local signaling and real WebRTC. `FRONT_CROSSPLAY=1 node check-rooms.mjs` uses public signaling and the native Rust test client to check both hosting directions.

## Publishing

Push to `main` to build and deploy `pages-dist/` with GitHub Actions. For the custom domain, point the `game` CNAME at `burger-tech.github.io`, then set the domain in Settings → Pages and enable HTTPS after certificate issuance.

`desktop/Cargo.toml` defines the release version and the in-game label. Match it in the root `Cargo.toml`, `package.json` and `desktop/README.md`, refresh both Cargo lockfiles and `package-lock.json`, then run `npm run check:version`. Push a matching tag such as `v1.9.0` to test and publish the Windows x64 ZIP, Linux x86-64 tarball and `SHA256SUMS` to GitHub Releases.
