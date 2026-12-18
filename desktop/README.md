# Offensive Front 3D 1.11.0

Run OffensiveFront.exe on Windows 10/11 x64 or ./offensive-front on x86-64 Linux. The Linux build needs glibc 2.34 or newer, X11 or XWayland, and OpenGL. Unpack the archive before launching.

## First match

On the welcome screen, click **Map** to cycle from the original **Shattered Isles** to **Archipelago** (separate home islands), **Continents** (two groups of seven), or **Pangaea** (one connected mainland). Click **Seed** to replace the number with decimal digits (0 through 4294967295; empty means zero), or choose **Random**. Start a campaign or host as usual. The campaign menu shows the preset and seed. The animated title backdrop stays on the original map until launch.

Each generated layout has fourteen equally sized starting territories. Rivers, shores, terrain and island navigation are rebuilt locally on the same 14,400 × 9,000 grid (10 × 10 tiles per terrain cell). The seed fixes the layout, not the simulation. LAN and online guests receive the host's map automatically; use matching builds. Protocol 2 rejects pre-map builds before assigning control. Old binaries can only display their generic disconnect error; the updated side reports a version mismatch.

Choose Relaxed, Standard or Veteran on the welcome screen. The selected difficulty controls bot decision timing, expansion and attacks. The host chooses it for everyone. Start campaign opens the 14,400 × 9,000 map paused. Click neutral land to expand or press Space to run the clock. After 60 minutes of campaign time, win by holding 55% of land or all rival capitals. At 120 minutes the largest realm wins, with population breaking land ties. Your realm can fall earlier. Protect your own castle.

- 1, 2, 3, 4 open Conquer, Build, Economy and Trade. Construction adds a visible model near the capital. Click a neighboring realm to attack. Click other frontiers to open more fronts, up to six at once. Click a shore you cannot reach by land to send a fleet.
- Select 1x, 3x or 6x with Tab. The default 1x runs 16 ticks per second (one game day every 1.25 seconds). Fast-forward advances both the victory and technology clocks. Space pauses.
- Drag or use WASD to pan. Scroll to zoom. Q and E rotate, T and G tilt. H centers your capital. Click the minimap to travel.
- F, P, N and Y place a fort, a port, a warship or a trade route. Click the map to confirm. Escape cancels.
- Click open water to send your nearest warship there.
- Ctrl+click terrain to send a public, color-coded rally beacon on the map and minimap. All nations can see it for 12 campaign seconds; another click replaces it.
- X toggles a survey grid in the tactical view. Adjacent hex centers are 24 tiles apart. It is a visual ruler only: expansion, attack targets, roads and territory remain on the original tile map. Photo mode hides it.
- F3 toggles the FPS readout. F2 switches between Quality and Performance and remembers your choice. Until you choose a mode, two consecutive seconds below 30 FPS automatically enable lighter water, shading and terrain detail for that session.
- F4 on PC toggles local ray-traced shadows, diffuse bounce lighting and water reflections. Quality mode enables them near the camera, while Performance mode and distant views skip tracing. Pressing F4 in Performance mode selects Quality with tracing and disables automatic switching.
- F6 on the map toggles photo mode: hide the HUD, realm colors and battle heat. Pan, zoom, rotate and tilt as usual; map clicks do not issue orders. The campaign clock keeps running unless paused.
- F7 cycles the moving sun, golden hour, high noon, sunset and blue hour. At blue hour windows and roadside lanterns light up under the moon. Lighting is local to your device. Use G to lower the camera, T to raise it and Q/E to orbit. On the map, F6 hides the interface for photos. Press Space first if you want to pause a solo match.
- Escape opens or closes the menu. F11 toggles fullscreen.

Recruitment compounds at a base rate of 7.5% per game day, calculated in 20 steps. Each of the first 10 barracks adds one percentage point. Depleted armies recruit at least 1.4% of total population per day until the military target is reached. The starting target is 48% or 6,000 troops. Economy shows the current target and supply constraints. Soldiers count toward population and reduce the workforce. Food and gold shortages cause desertion.

## Chat, resignation and spectating

In LAN and online matches, press **Enter** on the map or click **Chat**. Pick **Need gold**, **Ally?**, **Thanks**, **Retreat**, or use the arrows to choose an **Attack** target. These are public messages, not orders. Alternatively type up to 48 printable ASCII characters and press Enter. The host filters messages and relays one per seat every two real seconds. The event feed marks each line with the sender’s realm color. Choose a realm and click **Mute** or **Unmute** to filter future lines locally for this match. Use updated clients and host for these features.

In solo or multiplayer, **Escape → Resign → Resign and spectate** permanently gives the realm and its armies to the AI. You cannot reclaim it or win through it. Losing your capital also puts you in **Spectating** mode. Pan, rotate and zoom normally, inspect any realm and watch all fronts. You can read chat but cannot send messages or orders. Select **Leave match** to exit. The host retains clock controls; leaving as host ends the room for everyone.

## Accessibility and controls

During a match, press Escape and choose **Accessibility**. Click the palette to cycle between Original, Deuteranopia / Protanopia and Tritanopia. The choice follows each realm on the map, minimap, banners and match report. Turn on **Strong borders** for wider, high-contrast territory outlines independent of hue. Hover over a line in the match report to read the nearest realm and its territory share.

**Interface scale** cycles through Auto and 75%–200% in 25-point steps. Auto uses the window’s DPI-adjusted size. The HUD and menus each cap the requested scale to fit the window.

**Escape → Rebind keys** lists the current bindings for camera movement, panels, placement (including B for roads), pause, speed, home, recall and survey grid. Click an action, then press a letter (except M), digit, arrow, Space or Tab. If a key is taken, the screen names the conflicting action; pick a different key or press Escape to cancel. **Reset defaults** restores only the bindings. Changes are local and saved automatically in the same settings file as audio on desktop, or in browser local storage when available.

## Grand campaigns and experimental eras

On Shattered Isles the islands retain their familiar outline but now have 100 times the territory: 129,600,000 tiles, of which 62,546,900 are land. Each tile can be captured separately. The first 2,500 tiles form the productive core; frontier farmland contributes at 1/30 of the core rate to housing, harvests and growth. Click near a capital dot on the minimap to snap to it. Scroll out for the strategic atlas. Lighting changes with the moving sun on terrain, waves and buildings.

Enable Experimental eras on the welcome screen before starting. All realms share the same clock and retain earlier discoveries. In multiplayer the host chooses.

- 00:00 Ancient — agriculture and founding settlements.
- 12:00 Classical — irrigation increases harvests by 25%.
- 24:00 Medieval — guilds increase market production from 26 to 39 gold/day at full staffing.
- 36:00 Industrial — railways speed up overland trade by 50%.
- 48:00 Modern — mechanization raises front throughput by 30%.

## Sound and music

Every sound is synthesized by the game: war drums and horns when an attack sets out, a fanfare when you take a realm, a gong when another realm falls, a warning horn on invasion, hammering for construction and coins for trade. The new 6/8 score combines bowed chords, harp, ambient wind and drums that respond to active battles. Stereo reflections, overlapping sound limits and automatic music ducking keep notifications clear. A rising chime marks a new era.

Toggle Music and Sounds in the Escape menu, or press M for music. Linux audio uses ALSA (libasound.so.2, which PipeWire and PulseAudio also provide). Without it, the game runs silently.

The game remembers audio, graphics mode, PC ray tracing, survey grid, FPS preference, lighting, bot difficulty, experimental eras, game speed and the last room code used to join. Joining a host does not overwrite your campaign defaults. Settings live in `~/.config/offensive-front/settings.txt` on Linux (or under `$XDG_CONFIG_HOME`), `%APPDATA%\OffensiveFront\settings.txt` on Windows, or `front.settings` in browser local storage when available. To restore automatic performance switching, remove the `graphics=` line while the game is closed.

## Rendering and PC lighting

The detailed view uses scanned surfaces and normal maps, a panoramic sky and local settlement scenery. Cottages, gates, garden fences, orchards, fields and undergrowth are decorative: only the strategic buildings affect production, and the worn lanes are not paid trade routes. Distant views use simpler models. The browser uses WebGL and traces terrain shadows and shoreline reflections from the map atlas instead of tracing individual models; add `?msaa` to the URL to request anti-aliasing.

In Quality mode, low sunlight casts terrain shadows across valleys and shallow water on both PC and WebGL. Zoom in at a harbor to see the refracted seabed, moving bands of foam and ship wakes. Try F7 at golden hour or blue hour for sun and moon reflections.

On PC, F4 turns local ray tracing on or off. The OpenGL shaders trace sunlight and water reflections against a 384 × 384 tile height field of nearby terrain, trees, buildings and visible moving objects including ships and soldiers. Four short rays per shaded surface sample approximate a single diffuse bounce: nearby objects block skylight and tint the remaining light. Long shadows use a directional sweep so narrow masts still cast continuous shadows at sunset. The renderer updates moving geometry separately each frame. This single-layer technique approximates overhangs, narrow surfaces and hidden details. It does not require DXR hardware and is not full path tracing. Zoom close to see the effect. F3 indicates when tracing is inactive in the distant view or Performance mode.

The material atlas and sky are adapted from CC0 Poly Haven scans. See `CREDITS.txt` (source: `assets/CREDITS.txt`).

## Camera and match report

The mouse wheel zooms toward the cursor, and the camera eases into place when you jump home, use the minimap or click a front. When a match ends, the report charts every realm's share of the land over time, alongside your peak army, realms conquered and buildings raised.

## Fleets

- Click any coast you cannot reach by land: another island, or a rival across a bay. A fleet sails with the attack-force share of your uncommitted troops.
- Fleets need a coastline to launch from. Troops at sea leave your army until they land, so your home is thinner while they sail.
- The fleet storms the beach nearest your target. Neutral beaches are cheap, and defended ones cost troops in proportion to the defender's density and barracks. Survivors open a front toward the target, or merge into an existing one.
- Up to three fleets can be at sea. Your courses are drawn in gold, and fleets bound for your land are drawn in red with an alarm. Every ship carries a troop count.
- Bots stranded on a finished island launch fleets, and the others occasionally raid a coast.

## Map features

Forts, ports, trade routes you draw yourself, a world food market, warships and sea battles, soldiers visible on the map, new water and rivers.

## Forts

- Press F, or Build → Fort, then click your own land. Each fort protects your tiles within 28 tiles, shown as a ring.
- Attackers pay 2.5× troops per fortified tile, and fortified ground counts double against their advance. Hover any land to see whether it is fortified.
- Forts start at 400 gold and each one costs 28% more. They must stand 24 tiles apart, up to 24 per realm. Taking a fort's tile hands it to the conqueror.
- Bots build forts facing their strongest neighbor.

## Rivers

- Rivers run from the highlands to the sea through the valleys. Every machine generates the same rivers from the map.
- Attackers pay 1.6× troops to ford a river tile, and the crossing counts double against their advance. This also slows expansion into the wilds. Rivers stack with forts, so a fortified river line is a strong defense.
- Hover a river to see the crossing cost.

## Ports, routes and the market

- Press P, or Build → Port, then click your own coast. Ports cost 500 gold and 30% more each, up to six.
- You can run one trade route, plus two more for each port.
- Press Y, or Trade → Routes → Auto route, then click another realm's land. The card previews the path and the gold per delivery before you commit. A route needs ports at both ends to go by sea; otherwise wagons travel overland, which needs both capitals on the same landmass.
- Press B or Trade → Routes → Draw road. Start on your land, drag or click to place bends, and release or click on a peaceful partner. Pan with WASD or right-drag, or use the minimap to jump to a distant partner without losing the draft. Backspace undoes a point and Esc cancels. No sea crossings. The limit is 256 points and 30,000 tiles. Only one route per partner; close an old route first.
- A road costs 50 gold plus 1 per 10 tiles rounded up. Wagon deliveries pay 50% more than an automatic land route of the same straight-line distance. Detours cost more without inflating the payout. The road disappears if either endpoint changes hands, war breaks out or you close the route.
- Merchants depart every 10 game days and cover 16 tiles per second at 1x before railways. Each delivery pays you and pays your partner half as much. Longer routes pay more, sea routes pay more per tile, and each market adds 12%.
- Routes close when either side loses its port or capital, or when the two realms go to war. The Routes tab lists every route, its merchants under way and gold earned. Click × to close one.
- Trade → Market buys or sells food in lots of 500 or 2,500. The price follows the world's food per person, and every lot moves it by 2%, so large orders cost more.
- Trade → Diplomacy holds bilateral deals and alliances.

## Warships and naval combat

- Press N, or Build → Warship, then click water your ports can reach. Warships cost 450 gold and 25% more each, up to eight.
- Warships fire on enemy ships within 42 tiles. They target warships first, then troop transports, then merchants. Merchants are attacked only when their owner or their partner is at war with you. A sunk merchant's cargo goes to the attacker.
- Shelled transports lose troops before they land. Damaged warships smoke, and every hit is shown with muzzle flashes and splashes.
- Click open water to send your nearest warship there. Health bars appear when you zoom in.

## Armies and water

- Every front is shown as a formation of soldiers with a banner. They march toward the fighting and clash with a line of defenders. The formation grows with the troops committed.
- The sea has rolling swell, depth-tinted shallows, caustics, breakers, whitecaps and sun glitter. Forests cast shadows on the ground.

## Multiple fronts

- Each click on a new enemy, or on wild land, opens a front with the attack-force share of your uncommitted troops.
- Clicking an enemy you already attack reinforces that front and re-aims it.
- Fronts share your realm's advance rate in proportion to the troops committed, so one big push still moves fastest.
- The Fronts panel above your realm lists every front. Click a row to fly there. Click x to recall that front alone. R recalls all fronts.
- Veteran bots also run two fronts at once.

## Reading the battlefield

- Realm names and troop counts sit on each territory and grow with it. Your realm reads YOU.
- Gold arcs show your advance and the troops still committed. Red arcs show invasions of your land.
- Freshly taken land glows like embers, so active fronts stand out from a distance.
- Hover any land for its owner, troops, defense per tile and the force your attack would commit.
- The feed under the top bar reports invasions, fallen realms and alliance changes.
- The white outline on the minimap shows what the camera currently covers.
- Shift + mouse wheel, or [ and ], adjusts attack force in 5% steps.

## Trade and alliances

Press 4 and open Diplomacy, then use the arrows to select another nation. Buy or sell 500 food at the displayed price. Bots trade immediately if they have enough reserves. Players can accept or decline offers. A pending offer can be withdrawn and expires after 120 game days. Trade moves actual stocks between nations.

An **alliance** blocks mutual attacks indefinitely. You can have two allies (gold labels); allies do not share victory. **Non-aggression** blocks mutual attacks for 180 game days without using an ally slot. Renew to reset the timer to 180 days, or upgrade to an alliance. Either agreement stops active fronts. Breaking either, or attacking within 30 days after expiry, is announced as betrayal and damages trust for at least 360 days.

**Gift** offers 200 gold. **Demand** asks a weaker land neighbour for 200 gold. A paid demand hurts relations and starts a 180-day cooldown. Bots consider your troop advantage and their opinion of you, keeping 200 gold in reserve. Other players can accept or decline gifts, demands and treaties; resources and eligibility are checked again at acceptance.

The panel shows the partner’s opinion of you (−100 to +100) and treaty timers. Food deals, trade routes, gifts and common enemies improve opinion; unprotected borders cause friction. Bots weigh both opinion and relative army size when considering treaties, with a lower bar for non-aggression. Human decisions are always their own.

## Play together

**Online cross-play:** Choose Online & LAN multiplayer → Host online room. Share the 12-digit code or click Copy invite. Friends on desktop can type the code or paste the invitation with Ctrl+V, then select Join match. Browser players can open the invite or enter the code at https://game.bergsmaservers.win/. Either platform can host. Use version 1.11.0 on desktop for cross-play.

Only play with trusted friends. PeerJS Cloud handles signaling and WebRTC establishes encrypted game connections. Third-party network traversal services can be involved, peers may learn network addresses, and anyone with the code can join. Restrictive networks may block connections. Keep the host active. No port forwarding is required for online rooms.

**Desktop-only trusted LAN:**

1. One player chooses Online & LAN multiplayer → Host LAN. Share the IPv4 address on your private network.
2. Other desktop players type the IPv4 address without a port and click Join match. If a firewall prompts, allow TCP 5175 on your private network only.
3. The host returns to the map and presses Space. Only the host changes speed or pauses. Menus leave a network match running.

Up to 14 people play in one match. AI controls open realms. On both LAN and online rooms, AI plays a disconnected guest’s nation while the host holds it for 30 seconds. Choose **Join match** again with the same address or code, without quitting the app (browser: use the same tab). Updated host and guest builds are required. Older guests can still join open seats. Closing a LAN host ends the match. In LAN mode anyone able to connect to the host port can join. Do not forward it to the internet.

**Online host recovery:** A broken connection can also mean only one guest lost connectivity. Check with the host first. If the host is still playing, rejoin normally. Otherwise the lowest-numbered connected guest on an updated build can select **Recover as host** to reopen the same code, paused at the latest received state. Retry if PeerJS has not yet released the code. Other guests must manually rejoin within 30 seconds of reopening to reclaim their seats. The new host presses Space to resume. There is no automatic migration or disk save: recovery requires signaling and the designated guest’s running game. Recent unreceived orders and partial simulation progress between snapshots may be lost.

## Replays

Completed solo and multiplayer matches are recorded as `.ofr` files. Desktop saves automatically beside `settings.txt` in `%APPDATA%\OffensiveFront` on Windows or `$XDG_CONFIG_HOME/offensive-front` (normally `~/.config/offensive-front`) on Linux. **Save replay** in the report saves the same recording, or downloads it in the browser. The host shares the recording with connected guests at match end.

Select **Watch replay** on the welcome screen. Pick a saved match (newest first), or choose a file in the browser. To import a shared replay on desktop, copy it into the settings folder. Replays require a matching game and replay format version. They contain the seed, game settings, changes of player seats and timed orders, not video or camera movements. The recording limit is 8 MB; if the order log fills up, the match continues without a savable replay.

Use **Space** to pause or resume and **Tab** to cycle 1×, 3×, 6× and 16×. Drag or use WASD, scroll, Q/E and T/G to follow any realm. Orders are disabled. Playback stops at the end or if a periodic realm checksum disagrees. Choose **Exit replay** to return to the welcome screen.

## Campaign saves

Solo play autosaves every three minutes of campaign time. **Escape → Save campaign** writes the same checkpoint immediately. **Resume campaign** on the welcome screen and **Escape → Load campaign** in solo play restore it paused. Press **Space** to continue. Hosts may save manually; guests cannot. Loading restores the host’s realm in solo play, with other seats controlled by bots. Open a new room to host again.

Desktop saves use `campaign.sav` beside `settings.txt` in `%APPDATA%\OffensiveFront` on Windows or `$XDG_CONFIG_HOME/offensive-front` (default `~/.config/offensive-front`) on Linux. The browser uses the current site's local storage, not a cloud account. Clearing site data deletes the checkpoint. If storage is blocked or full, the game reports a save failure.

## Source build

Run cargo build --release from desktop. The renderer uses Macroquad and the simulation is shared with the Rust project in the parent directory. No web build, Node runtime or external assets are required. Run cargo test --release for simulation and network tests.

For repeatable native rendering checks, set `FRONT_WARP=0`, `FRONT_PHOTO=1`, `FRONT_LOOK=harbor` (or `broadside`), `FRONT_ZOOM=75`, `FRONT_TILT=0.2` and `FRONT_CAPTURE` to a PNG path. `FRONT_LIGHT=4` selects blue hour. Set `FRONT_TIME` to freeze the animation clock in seconds. A single capture with `FRONT_FRAME=64` reports a 60-frame average after four warm-up frames. For motion checks use a new, empty directory and `FRONT_CAPTURE='path/shot-{frame}.png'`: the camera renders frames zero through `FRONT_FRAME` inclusive at 24 animation steps per second, independently of rendering speed. Sequence capture stops before replacing an existing frame.

Cinzel and Inter are included under the SIL Open Font License. See FONT-LICENSE.
