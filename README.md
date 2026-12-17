# Offensive Front

A territorial strategy game about growing a population, managing an economy and competing for control of the Shattered Isles.

- [Play the browser edition](https://game.bergsmaservers.win/) — the same 3D Rust campaign compiled to WebAssembly, with solo campaigns and private online rooms. Use a WebGL-capable browser, mouse and keyboard. Click or press a key to enable audio.
- [Download for Windows](https://github.com/Burger-tech/offensive-front/releases/latest) — extract the ZIP and run `OffensiveFront.exe`.
- [Desktop guide](desktop/README.md) — 3D campaigns, experimental eras, player-drawn roads and LAN play. Build from source on Linux or Windows with `cargo run --release --locked --manifest-path desktop/Cargo.toml`.

## Campaign saves

Solo campaigns autosave every three campaign minutes. Use **Escape → Save campaign** before closing the game to keep more recent progress. Choose **Resume campaign** on the welcome screen or **Escape → Load campaign** in solo play. Press **Space** to continue.

Manual saves and autosaves share one checkpoint per desktop user or browser profile. Browser saves use local storage on this site; clearing site data removes them. Hosts can save manually, but guests cannot. Loading always starts a paused solo game, not a restored multiplayer room.

## Campaign maps

The 3D game starts on **Shattered Isles**. Click **Map** on the welcome screen to cycle through **Archipelago**, **Continents** and **Pangaea**. Click **Seed** to replace the number (0–4294967295), or **Random** to roll one. Use the same preset and seed to replay a layout; bot decisions can still vary. The host chooses for everyone, including late joiners. The legacy 2D edition remains on its baked map.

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

## Publishing

Push to `main` to build and deploy the static game with GitHub Actions. Install Rust stable and Node.js, run `npm ci`, then run `rustup target add wasm32-unknown-unknown` and `npm run build:pages` to produce `pages-dist/` with relative URLs for the GitHub project path or `game.bergsmaservers.win`. The Pages build never connects to the LAN server. For the custom domain, point the `game` CNAME at `burger-tech.github.io`, then set the domain in Settings → Pages and enable HTTPS after certificate issuance.

For a Windows release, update the desktop package version and lockfile, commit, and push a matching tag such as `v1.7.0`. Actions runs desktop tests, builds on Windows x64, and publishes the ZIP and SHA-256 checksum to GitHub Releases. Generated archives are not part of the Git history.

For the browser smoke test, run `npm ci`, `npx playwright install chromium`, then `node check-pages.mjs` after building Pages. `node check-rooms.mjs` exercises two players using local signaling and real WebRTC. `FRONT_CROSSPLAY=1 node check-rooms.mjs` uses public signaling and the native Rust test client to check both hosting directions.

## Legacy 2D browser edition with a local server

### Play on a trusted LAN

Run one x86-64 host. The executable contains the browser client and game server. On Windows run offensive-front.exe. On Linux run `chmod +x offensive-front-linux` and `./offensive-front-linux`. Keep its console open. If a firewall asks, allow TCP port 5173 on the private network. The server listens on all IPv4 interfaces by default. Pass an address such as `192.168.1.50:5173` as the first argument to bind just that interface.

Everyone opens the LAN link printed by the host in a browser. If you have several network adapters, use the address on the same network as your friends. You can also open the base address and choose Multiplayer.

- Enter a name and join. The first player controls the lobby, match speed, pause and reset. Start once at least two people are connected.
- One shared match supports 14 realms. AI controls open seats. Joining mid-match takes over an available surviving realm. The standard multiplayer goal is 55% of the land or all rival capitals.
- Opening menus leaves the game running. Click the LAN button to see the roster or leave. If the host player disconnects, another player gets host controls. The server process must remain running.
- Reload the same tab to reconnect. Disconnected seats are held for 30 seconds. An empty match resets after those reservations expire. Matches live in memory.
- This is an open LAN lobby with unencrypted HTTP and WebSockets. Anyone able to reach the address can join. Keep it off the public internet.

## Develop

Install Node.js, Rust stable and a native linker. Run `npm ci` then `npm run host`. The build generates terrain data and bundles the web assets into the Rust executable. Use `npm run build` before rebuilding Rust after client edits. The standalone web development server runs single-player only.

The Rust server owns the 20 Hz simulation, player assignments, AI, orders and economy for multiplayer. Browser JavaScript handles input, graphics and local single-player simulation. Map generation is shared through bake.mjs.

Run `cargo test --release` for native checks. With Playwright Chromium installed, run `npm test` and `npm run test:lan` after a release build. Set CHROMIUM_PATH to select a local Chromium executable. The multiplayer test starts a temporary server on loopback port 5197.
