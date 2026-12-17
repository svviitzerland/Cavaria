# Decisions
| # | Decision | Why |
|---|---|---|
| 1 | Concept: the Listening Mountain | See DESIGN.md |
| 2 | wgpu + winit + cpal, no engine | Control over lighting and windowless rendering for self-testing; see TECH.md |
| 3 | No ECS | Hundreds of entities; plain structs are easier to save, test and read |
| 4 | Procedural art and sound | Coherent style, no licence risk, melodies must be generated anyway |
| 5 | Player has no hunger, tools have no durability | Both are commonly called chores |
| 6 | Kin can climb any wall | Removes the main cause of stuck colonists |
| 7 | Stations are single-tile objects with larger sprites | Much simpler placement, saving and pathing |
| 8 | Panels pause the world, planning does not | Reading lyrics and recipes should not be punished; marking work is part of play |
| 9 | Interface scales in half steps, world in whole steps | Keeps the pixel font and art crisp |
| 10 | Balance is checked by bots in the test suite | Difficulty spikes show up as failing tests |
| 11 | Kin may discover places on their own | Makes the colony a source of wonder, and shows on the map |
| 12 | Smallest window is 1180 x 700 | Panels need the room; smaller text would be unreadable |
| 13 | The song for the next world is kept in its own file | It must outlive both the old world and the session |
| 14 | The world is endless, in 200 x 800 regions generated per region from the seed | Players asked for a world without walls; regions are deterministic and order-independent, so travel never changes what is found |
| 15 | Far regions fold into compressed memory, not files | Saves stay one atomic file; a region is about 20 KB folded |
| 16 | Real CC0/CC-BY recordings replace synthesised digging | Digging "sounded like a song"; earth must sound like earth. Synth stays for magic only |
| 17 | Tool classes with a hand fallback, Minecraft-like | Different materials need different tools; nothing is ever impossible except stone by hand |
| 18 | Trees fall as one body and drop all their wood on landing | Vanishing trees read as a bug |
| 19 | Colony, clan and nature state is saved by field name (save v3) | These systems change most; a new field must never break a save |
| 20 | A press is held until the world steps | On fast screens half the frames have no step and presses were lost |
| 21 | Clans trade by tally and trust, never by currency | Keeps barter readable and makes trust the thing you earn |
| 22 | Alerts are a few words with an icon; the HUD, not the simulation, decides their kind | Players said the old cards felt like a website. The sim keeps saying title, body and colour, so 70 call sites stay untouched; a tested classifier in hud.rs picks danger, discovery, colony or info, and the full text waits behind a hover |
| 23 | One right column: an icon rail at the screen edge, one goal at a time | "Everything on the right is untidy." Forecasts show only when a day or less away; the goal's how-to opens on hover instead of always printing three lines |
| 24 | Teach with contextual key prompts, not text | Like action games: a key cap and two to four words over the thing, gone once done, never again once learned. Data in hints.ron; learned ids in Ext; learned when done in the right situation or after being shown, so players who already know never see it |
| 25 | Hands and stations craft in different places: a pouch in the pack, and a view of its own per station | Players found one recipe list with different contents confusing; a station should feel like that station, and the few hand recipes should be one click away and point at the Workbench |
| 26 | Station makes take a short moment (0.9 s) in the view; hand makes are instant | The blow, sparks and sound make a make feel earned without slowing anything; nothing is spent until the moment ends, so leaving costs nothing |
| 27 | Kin fill station orders from the Stores through the Cook job | Reuses the cooking task and priorities instead of a new job column; orders sit in `Ext.work`, so saves keep their layout |
| 28 | Multiplayer through an authoritative dedicated server in its own repository (Cavaria-Server) | The world is too large and too lively (liquids, Kin, raids) to keep identical on several machines; one owner cannot drift. See below |
| 29 | The wiki is static files fed by data the game exports itself | No build step or framework to maintain, and the numbers cannot drift from the rules |
| 30 | Kin solve their own blockers: make missing tools (bare hands only for the first axe), light the dark, mend raid damage, keep a few stock lines, replant | Players saw Kin idle on "give me an axe"; a colony should look after itself, but player orders still come first |
| 31 | Free time goes to song practice at the fire, counted separately from work | Better than standing about, and honest about how much real work exists |
| 32 | The land around home is surveyed into short lists every 5 s | Choosing a chore reads a few spots instead of scanning thousands of tiles |
| 33 | The site opens in English and looks like a game's home: dark only, the game's pixel font for headings, Indonesian loaded only when picked | The owner found it too much like docs. English reaches more players, and English readers download no translation |

## 0.2 balance
Checked by `balance_of_progress`, a bot that plays from bare hands to a Chimesilver Pick through real inputs (three seeds; raids and Hush Tides off).

| Step | Before | After | Asserted |
|---|---|---|---|
| Workbench | 0.3–0.4 min | 1.0–2.7 min | 0.75–4 |
| Flint tools | 2.2–2.7 min | 5.4–8.3 min | 4–10 |
| Forge | 5.7–7.4 min | 10.4–12.6 min | |
| Copper pick | 9.3–11.9 min | 13.6–20.5 min | 11–24 |
| First silver | 16.8–22.7 min | 20–25.6 min | |
| Silver pick | n/a | 27–39 min | 24–55 |

- **Tools:** each tier is ×1.7 faster: wood 0.55, flint 1.0, copper 1.7, silver 2.9, steel 4.9, ember 8, heart 13. Bare hands: 0.18 on wood and 0.3 on earth (about five times slower than flint), and nothing on stone.
- **Hardness:** each layer's stone takes about 1 s with that layer's pick (stone 1.5, chimestone 3.6, choirstone 5.5, emberrock 8.5, hushstone 14). The first ore of a tier takes about 3 s with the least pick that can cut it (copper 3.0, silver 6.5, deepsteel 9.5, emberglass 16, heartsong 26). A trunk takes 4.0 s with power 1, so about 22 s by hand.
- **Costs:** Workbench 12 planks + 4 wood. Flint pick 14 stone, 4 wood, 4 fibre. Forge 40 stone, 14 clay, 6 coal. A silver bar is 4 ore. From silver up, tools need the bars of the tier below and something from another layer (quartz, chitin, obsidian, hushsilk).
- **Scarcity:** a tree gives two logs in three. Metal ore never lies within 24 tiles of the grass. Surface copper ×0.4, Rootways copper 2.6→1.6, silver 2.0→1.4. The home copper seam is 28+ deep. Torches cost resin (from felled trees) or coal. Fresh food loses a sixth each dawn. Chests give half as much, and a charm half as often. The start kit is smaller.
- **Kin:** fell trees only with an axe of their own or one in the Stores. With nothing to do they fetch and forage instead of idling. Farming continues until the larder holds 12 days.
- **Raids:** Dimmers are thieves. When a raid ends, Kin they knocked down near the Hearth get back up, so an undefended colony loses Stores, not everyone.

## Menus before play (0.3)
- **No blinking:** the seed box was focused on open and its hint alternated with the caret at 2 Hz, which read as a flashing "chance" label. Boxes now open unfocused, hints never blink, and the caret blinks once a second and holds still while typing. A client test asserts the screen is unchanged frame to frame until a box has focus.
- **One look:** a bronze-rimmed frame, chunky buttons lit amber when selected, inset text wells, pixel sliders and switches. Keys and pointer share one selection; hovering only takes it when the pointer moves.
- **Title:** Singleplayer, Multiplayer, Settings, Quit over the living title world, darkened top and bottom. No Continue: Singleplayer is one step from every world.
- **New World:** a name (defaults to the seed's own name) and a seed (pre-rolled, dice to reroll). The preview reads only what the generator decides before any region exists (name, climate, omen, ground heights): under a millisecond. No other options, as `Game::new` takes only a seed.
- **Loading:** worlds are made or read on a thread; the bar eases towards an estimate, fills when the world arrives, and the screen fades through black into play. At least 0.9 s so it reads as a moment rather than a flicker.
- **Logo:** one idea, the word cut out of the mountain: lantern-lit stone letters, carved deep, grass on their open tops. Painted pixel by pixel in `gfx/logo.rs`, drawn at whole-number scales only. The icon is the logo's C as a cave mouth with the hearth fire inside; 16 px is hand-drawn.
- **Multiplayer:** this branch has no network. The menu returns `Act::Join { name, addr, player }`; `client::connect` is the seam, a stub that fails with a plain message until the network branch replaces it. Server status shows a neutral dot, never invented numbers. Servers live in `servers.ron` beside the settings; joining remembers a server and moves it to the top.

## 0.3 playing together
Players asked for multiplayer; the server lives in `../Cavaria-Server` and depends on this crate by path.

- **Headless build.** A default-on `client` feature gates the window, renderer, sound and UI (wgpu, winit, cpal, fontdue, image). The server builds with `default-features = false` and gets the simulation, saves and `net` only. The game's own build and tests are unchanged.
- **One protocol, one place.** `src/net` holds the message types, framing and version, and the player's side of a connection. Server and game share the definitions, so they cannot drift. postcard frames behind a 4-byte length; server frames over 512 bytes are lz4-packed. Plain TCP on 7777 for now: the simplest thing that works; UDP or QUIC can replace it later without touching the messages.
- **Authoritative server, thin clients.** The server steps the world at 60 Hz and owns the save. Players send `Input` every tick and `Cmd`s as they happen, and render a copy of the world they never step. No prediction yet: on a LAN it feels like playing alone, across the world your own movement lags by the round trip.
- **Each player steers a Kin.** The Lantern already made "the person you steer" a Kin taken out of the colony. A guest gets the same: an idle Kin near the Hearth (a newcomer if the colony is small), with their own pack. The first player steers the world's own Lantern-bearer, so a single-player save can be hosted as it is. Leaving returns the Kin to work and the pack to the Stores; if the first player leaves, the next takes over the world's Lantern.
- **Guests reuse the player's rules by swapping, not by a rewrite.** About 400 lines across the sim read `Game::player`. Turning it into a `Vec` would touch all of them and change the save layout. Instead a guest's `Player` is swapped into `Game::player` for their controls and commands, and swapped back. Every check (reach, tool tiers, cooldowns, placement, travel) applies to guests through the same code. The cost: world-wide systems (creatures choosing prey, drops flying to you, raid and siege checks) still see only the first Lantern. Guests can fall, drown and burn but are not hunted. Lifting that means teaching those systems about many targets, one at a time.
- **Saves stay compatible both ways.** Guests live in `Ext` (RON, `#[serde(default)]`), and any left in a save are folded back into the colony on load, so a server's save opens alone and an old save opens on a server. No postcard layout changed.
- **Sync: simple first, measured.** Join = the whole world as an ordinary save, seen from your Kin. Then: changed ground as 16 x 16 chunks every tick (to players who have that region), whole regions on approach, the moving world (players, Kin, creatures, drops, shots, Stores, time) at 20 Hz, everything else at 1 Hz, effects within earshot. Panels opening and pickups go only to the person concerned. About 29 KB/s per player measured with two players walking; a join is a few hundred KB.
- **Defence in depth on the server.** Frames from players are capped at 64 KB and never decompressed; lengths are checked before allocating; 400 frames a second at most; a player who cannot keep up is let go instead of buffered; every command passes `Game::allowed` (indices, mark size, travel only from the Hearth to a real destination, no ending the world); inputs are clamped; names are 1 to 24 letters, digits and spaces, unique; versions must match exactly and a mismatch is refused with both versions named.
- **Shared worlds do not pause.** Panels and menus stop your controls, not the world; the server waits only when nobody is connected.

## Store-page screenshots
The README and site shots were plain captures: the crew in a row on flat ground, empty dirt, beasts posed side by side. They are now staged scenes, `cavaria shot show:<name>` in `src/shot/show.rs`.

- **Built, not found.** Each scene lays its own ground, rooms, tunnels, ore, lamps and water, then places the Kin with a task and a mark. The game runs a few seconds so swings, sparks, flames, snow and arrows are live; each tick the Kin are put back on their marks and struck rock is kept just short of breaking, so the vein is still there for the picture.
- **Framed in the game.** The camera and zoom are set per scene (zoom 4 to 6 at 1920 x 1080, the hero at zoom 5 at 3200 x 1440), so `site/tools/make-shots.py` only scales. No HUD; the floating numbers of a fight are drawn the way the HUD draws them, and nothing else of it.
- **Action over catalogue.** One beast mid-fight (the Moth Regent at night) instead of all four in a line; a night raid at the door instead of shades on open ground; a felled pine mid-fall in falling snow. Fewer pictures, each with one clear focus: the README shows the hero and six.
- **No tool advice.** Hovering or striking a block says what it is, how long it takes, or that it is too hard. It never names the tool to use. The owner wants players to find that out themselves.
- **Kin orders are a stepper.** "Ask the Kin" sits under the make button with - and + around the count. The old - button used a minus sign the pixel font lacks, so it showed as "?".

## Smarter Kin (0.3)
Players saw a Kin singing in mid-air over a shaft they had just dug, and Kin that stood about in holes. They wanted helpers that seem to think.

- **Only hands-on work may cling.** Kin climb anything with rock beside or a wall behind, and the settle check let any awake Kin hold on that way. So a singer whose floor was dug clung to the side of the new shaft and hung there. Now only digging, chopping, building and planting may hang on; anyone else waiting about needs ground, a platform or a ladder, falls otherwise, and drops what they were doing. Waiting spots (the fire, beds on the floor, strolls, following) must be firm and not at the lip of a drop.
- **Routes jump.** A route may hop a gap of one to three tiles (landing up to one higher or two lower, with head room checked) or step straight up a one-tile ledge. Nobody walks from one corner hold to the next across air any more. Jumps are only looked for where the very next tile has no floor, so flat ground costs the search nothing. Kin still move along tiles, not by physics: a hop is drawn as an arc between two route tiles.
- **Routes are checked as they go.** A route is planned once; if the ground under the next step has gone, the Kin stops, falls and thinks again. A Kin stuck in one tile on a route for four seconds also gives up the route. One that fails to find a way home twice cuts a step through rock instead of waiting to be carried home.
- **Songs are for the evening.** Daytime practice was a third to almost half of Kin time. Now a free Kin sings by day rarely and briefly; evenings at the Hearth are unchanged. Measured with `balance_of_colony` (12 days, idle player, four seeds): daytime practice 33-46% before, 5-7% after. Other waking time (work, meals, evenings) stayed about the same (38-52% before, 39-53% after); the freed time is rest and chat, since a colony with an idle player and no near trees has nothing left to do.
- **Help the Lantern bearer.** Free Kin within 40 tiles: run to fight beside them when a creature is on them (timid ones excepted), bring two of the best food from the Stores when they are below half health, mine the same seam or fell the next tree when they are at it (two helpers at most), and put a torch where they stand in the dark underground. With nothing to do at home, up to two go along with them when they are out. Checks run when a Kin is choosing what to do, and every second for those singing, chatting or running errands; searches are capped at 3000 tiles.
- **Short lines.** Bubbles say what they are doing in a few words: "I'll take this side.", "Dark here. I'll light it.", "Need a pick." The full reason stays in the Kin panel.
- **Stock lines doubled** (torches 24, fibre 60, wood 300, planks 60, coal 60), so a free day goes on filling them when there are trees in reach.
- **Lava bites at once.** It used to hurt on a fixed beat, so a Kin who hopped straight out could be unharmed.
## One look for the panels
The owner found the purple panels unattractive, and on the Kin panel the Lead button was hidden behind the detail pane.

- **Walnut and hearth gold.** Every in-game panel, tooltip, hint tag and menu frame now takes its colours from `src/ui/theme.rs`: dark walnut boards in a bronze rim, parchment text, hearth gold for what is chosen and for the main button, teal for the Kin, a muted red for danger. It suits a warm mining colony and the wood of the station views. Panels ask `Pen` for a panel, title, card, row, tab, chip, button or primary button instead of filling their own RGB.
- **Stations keep their own surface.** Crafting by hand sits on the plain panel. A station draws its own bench, brick or tile, with its own accent. The Loom's cloth is now indigo instead of purple.
- **The Kin row is laid out from the right.** Lead and Follow are placed from the row's right edge, the five job toggles to their left, and the name and status get what is left and are shortened. Nothing can slide under the detail pane at any window size. The layout lives in `KinLayout`, which the click test uses too.
- **Job toggles read at a glance.** Each job shows its tool. Off is dark and faded, on is lit, with one to three pips for its priority.
- **Fewer words.** Titles are one size, help lines are shorter, traits are names with the rest on hover, and the colony's food, beds and marked jobs sit in the header.
- **Version on the title.** A small "v0.1.0 · Alpha" tag sits in the bottom right of the title screen. It comes from Cargo.toml, so it is always right, and it helps with bug reports and with joining a friend on the same build.

## Releases and downloads
- **Two branches.** Work lands on `dev`. `main` holds what was released. CI (fmt, clippy, tests, headless build) runs on both and on pull requests to them.
- **Releases are made by Actions, never by hand.** The Release workflow takes a channel (alpha, beta, stable) and works out the version from the git tags and Cargo.toml (`scripts/next-version.py`): `0.1.0-alpha.N`, `0.1.0-beta.N`, then `0.1.0`. Stable only from `main`. Cargo.toml is a floor, so raising it starts a new version on purpose. The workflow never commits back, so the version lives only in tags.
- **The tag is made last.** Builds run first. Only when Windows, macOS and Linux all pass does the release job create the tag and the release, so a failed run leaves nothing to clean up.
- **The game reads its version from the build.** The workflow sets `CAVARIA_VERSION`. The title shows "v0.1.0 · Alpha 3", nothing after a stable version, and "Dev" for a build made by hand, so a bug report always says which build it was.
- **Fixed file names.** `Cavaria-windows.zip`, `Cavaria-macos.zip` (one universal app), `Cavaria-linux.tar.gz`. Links stay the same from release to release. The Linux build is made on the oldest supported Ubuntu so it runs on older systems too.
- **The site asks GitHub, live.** `/releases/latest` skips prereleases, and every build is a prerelease for now. So the Download button reads the newest five releases from the API, caches them for the visit and falls back to `releases.json`, which the Pages deploy writes. The Release workflow starts that deploy itself, because a release made with the workflow token starts no other workflow.
- **One link per system for the README.** GitHub cannot detect a system, so the README buttons point at `download.html?os=...`, which finds the newest build and starts the download.
- **Cache-busting.** Visitors with an old `site.css` saw new pages unstyled. `pages.py` now adds `?v=<hash>` to every css and js link, and site.js loads `id.js` with its hash too.
- **Not signed yet.** Signing needs paid certificates. The site says how to open the Mac app the first time.

## Kin who make their own way (0.3)
The owner wants the Kin smarter than any colony game's helpers. The last pass left them stuck at the edge of what they could walk to: wood ran out on seed 3 with trees in sight, felled wood lay where it fell, and two helpers stood on one tile.

- **Platforms, not magic.** A route search may lay platforms where there is no floor: across a gap at floor level, or one under the feet to climb a step at a time. Each must hold where it goes, on rock or on the one before. A Kin only looks for such a way when no plain one exists, lays the first platform, then thinks again and finds the way one platform shorter. So it lays as few as it needs: over a six-wide gap it lays one or two and jumps the rest. Platforms come from the Stores, or are knocked up from wood on the spot. Up to 24 for one way, searches capped at 4000 tiles. On seed 3 two platforms open the whole east hill.
- **The job is kept.** While a Kin makes its way to a job, nobody else takes it, and it tries that job first next time. A Kin's own claim never blocks itself.
- **No two on one tile.** A work spot someone stands on, or is walking to, is not offered to anyone else.
- **Nothing left to rot.** A Kin picks up what lies within ten tiles before anything else, so the wood of a far tree comes home. Drops the Lantern bearer just dug are left for them for 40 s unless they walk away or fall. Fetching now reaches 120 tiles from home, and a drop that cannot be reached is left for a while.
- **Through rock to lit ore.** Ore one to three blocks behind the face of a lit tunnel is dug through to, only through stone, dirt and clay, never next to water. Only where a torch is up, since the dark is where Kin die. When ore is there but too hard for the tools they have, they ask for a better tool and make it.
- **Never through lava for a job.** A work route that wades through lava is refused, so they bridge it instead or leave it.
- **Safety.** Fighters pick the most hurt foe in reach, so they bring things down together. A Kin under 40% health away from home goes to the fire, where they mend faster.
- **Beds.** When Kin outnumber beds, one is made and put down near the Hearth, under a roof if there is room.
- **Measured** with `balance_of_colony` (12 days, idle player): idle 45/41/54/43% before, 25/37/42/38% after on seeds 1-4. Hands-on work 138-146 s per Kin-hour before, 157-208 after. Wood in the Stores at the end 0/48/13/13 before, 171/312/136/314 after. Trees felled 48/56/34/56 before, 66/82/56/94 after. Coal reached 60+ on seeds 1 and 3. One death on seed 2 (day 8, a Clapperwing) now that the colony makes a pick and digs the marked shaft into the caves. Before, nobody could dig it.
- **Route tables use a small local hasher.** The same routes, about a fifth less time per step.
## Lighter on laptops
The owner asked for more frames and less battery, with nothing looking worse. Measured with `cavaria shot perf` (a busy colony on day 3 with 15 Kin, a raid, a storm and a flooded pit) and `cavaria shot perf mem`. The bench prints checksums of the world after 3600 ticks and of the mixed sound, so a faster build is shown to play and sound the same.

- **The CPU side of a frame was already small.** About 0.4 ms at 1280x720 and 2560x1440 alike, since the world is drawn at art resolution and only the last pass runs at window size. The light flood was 90% of the scene build. It now works row by row in buffers kept between frames: light 0.21 to 0.13 ms, frame build 0.41 to 0.29 ms. Every test shot is pixel-identical.
- **The window loop no longer spins.** It ran in `Poll` mode and asked for a redraw on every pass, so whenever no frame was drawn (minimised, covered) the loop could run flat out. Frames are now asked for one at a time and the loop sleeps in between. Out of focus the game draws 30 frames a second; when the window cannot be seen it draws nothing and steps the world 10 times a second so music and the colony carry on. In focus nothing changes: vsync sets the pace.
- **The integrated GPU is preferred.** The game needs little GPU, and waking a laptop's discrete GPU costs battery. `WGPU_POWER_PREF=high` picks the fast one.
- **The atlas keeps only the rows it uses.** The 2048 square sheet is half empty, so CPU and GPU copies are 16 MB each instead of 32, and the game frees the CPU copy once the GPU has it. Peak footprint in the memory bench 269 to 220 MB. Most of what is left is the graphics driver's own, which appears with the first frame whatever the window size.
- **The mixer works out filters and pans once per voice,** not once per sample, and the sound thread no longer allocates for every buffer. 48 held voices 3.5% to 2.4% of a core, with the same samples out.
- **F3 shows the frame rate** and the CPU time of a frame, anywhere. It is the same switch as "Frame rate" in Settings.
- **Not changed.** Fat LTO with one codegen unit gave no gain beyond noise, so the release profile stays. `panic = "abort"` would turn a failed world load into a crash. The simulation costs about 0.03 ms a tick on average; its spikes are Kin route searches, left to the Kin work.
## One way to join a server
The owner found Add Server and Direct Connect confusing. They did nearly the same thing: Direct Connect joined, and the join then saved the server anyway.

- **One form, Join a Server.** Address first, since it is the one box that must be filled, then an optional name and the player's name. Join connects at once.
- **Saving is a switch, on by default.** "Save to my server list" keeps the server after the join, even when the join fails, so a typo can be fixed with Edit. Turned off, the join leaves the list alone.
- **Saved servers stay as they were.** Click or Enter joins, Edit and Remove sit on the row. Status stays a neutral dot until the server can answer a ping.

## Downloads without archives
The owner asked why the downloads were zip and tar files. From the next release each system gets one file to run.

- **The game was already one file.** Data, sounds, font and shaders are built in with `include_str!` and `include_bytes!`, and the art is drawn in code. So nothing needs to sit next to the binary.
- **Windows: `Cavaria-windows-x64.exe`.** `build.rs` packs the logo icon into the exe and writes the version into its details (with `winresource`, only when built on Windows). The release build already opens no console window.
- **macOS: two disk images.** `Cavaria-macos-apple-silicon.dmg` and `Cavaria-macos-intel.dmg`, each with the app and a shortcut to Applications. A universal app is twice the size for everyone, and a disk image is what Mac players expect. Both are built on one runner, and the Apple silicon build draws the icon for both, since the runner may not run Intel code.
- **Linux: AppImages.** `Cavaria-linux-x86_64.AppImage` and `Cavaria-linux-arm64.AppImage`, one runnable file each, with the .desktop entry and icon inside. Made with a pinned `appimagetool` on Ubuntu 22.04 for older glibc. System libraries (graphics, sound, windows) are not bundled, the same as the old tarball.
- **`SHA256SUMS`** sits next to the files so a download can be checked.
- **Old links keep working.** The site and the download page know the old names too, and use whichever the newest release has.
- **The site guesses the Mac chip.** Chrome and Edge say the architecture. Other browsers name the graphics chip (Apple M2, or Intel or AMD graphics). Safari only says "Apple GPU", so there the download page asks, with one line on how to tell. The home button shows the guessed chip with a small Apple silicon or Intel switch under it. The README keeps three buttons and adds one line with both Mac links.

## Kin who help, and know what not to do
The owner asked for Kin that are real help: lend a hand to a player at work nearby, fight only what they can beat, use the workstations, and never do what they should not. And lighter on the CPU, for the game and the server.

- **One list of what Kin never do** (`src/sim/manners.rs`). Always: dig under a player or the block a player is striking, open lava, dig the floor they stand on over a drop, or dig a spot planned for building. Unless a player marked it: dig what people made or put down, the floor under a workbench, bed or torch, next to water, or into a dark cave. Never fell a tree a player planted unless asked. Each refusal leaves a short reason in the Kin panel. Every rule has a test.
- **Helping any player, not just the host.** A free Kin goes to the newest block a player struck within 24 tiles. It mines the same ore or a free face beside them, never their block and never within two tiles of them, chops a tree, or lights the dark. At most two per player. A player's own drops are left to them for 40 s within 12 tiles, as before. Longer starved the Stores the player crafts from.
- **Fights by the square law.** Strength is total damage per second times total health, for both sides (Lanchester). Kin fight when theirs is at least 1.5 times the foe's (1.0 if Brave, 2.5 if Timid, doubled under 30% health). With a bow against something slower they keep away and shoot. Otherwise they run home and call for help, and up to three healthy Kin come. Bosses only with a player there and three or more on our side. Moths, boars and grazers are left alone unless angered. The numbers are in `assets/data/kin.ron`.
- **At home they hold.** During a tide or a raid, and near the fire, Kin strike what reaches them but do not leave the fire to chase. Chasing cost all five Kin on seed 1 in the first try.
- **Raids.** Able Kin with a weapon go to a door on the raid side, or four tiles out from the Hearth, at most four. The hurt and the timid go to the fire.
- **Priorities that change.** Food first when the larder is under six days, torches before dusk, then repairs, tools, beds, lighting, preserving, better tools, stock, more farm plots, saplings. Kin make a better pick or axe at the forge when the Stores can spare the bars, smelting them first.
- **What Kin spend.** Stock lines (now with stone and copper ore) and keep floors are data. Kin never spend below a keep floor, nor what a player's station order needs. This fixed the seed 9 regression: Kin had been using the coal and stone the player left in the Stores.
- **Routes.** Lava holds nobody up and is never walked through. A dug route never takes the floor under its own feet over a drop, so digging down is a stair. Routes cost more near hostile creatures, 40 per tile within 5.
- **Thinking within a budget.** Searches count their route tiles. A tile costs about 0.25 µs (48,000 tiles took 12 ms). New thinks stop once a tick has used 6,000 tiles. One think may use 12,000 (about 3 ms) before it is cut short and tried again next tick. After three cuts in a row one runs to the end, so nobody waits for ever. A work spot no route reached is skipped for 30 s by Kin from the same 8 by 8 area. Marked spots are not skipped, since building can open a way. Fleeing, kiting and getting out of lava are never cut.
- **Measured.** `bench_kin_thinking` (ignored test, a day with 15 and 30 Kin). "Before" is this work without the ceiling and the skip memory: the bench is new, so it has no older figures.

  | | 15 Kin before | 15 Kin after | 30 Kin before | 30 Kin after |
  |---|---|---|---|---|
  | Ticks per second | 123,900 | 152,400 | 94,000 | 112,900 |
  | ms per tick p50 / p99 | 0.004 / 0.013 | 0.003 / 0.026 | 0.004 / 0.043 | 0.004 / 0.040 |
  | Worst tick, ms | 12.8 | 7.8 | 13.4 | 5.7 |
  | Worst route tiles in a tick | 48,634 | 18,356 | 48,231 | 18,100 |
  | Route tiles per second | 903 | 586 | 1,284 | 928 |

  At 60 ticks a second, 30 Kin cost about 0.5 ms of each second of play. The worst tick dropped from most of a frame (16.7 ms) to a third of one.
- **The colony** (`balance_of_colony`, 12 days, idle player, seeds 1 to 4): idle 25/37/42/38% before, 16/32/36/34% after. No deaths, against one on seed 2 before. Work per Kin-hour 208/194/157/190 s before, 230/196/173/199 s after.
- **The bot** (`balance_of_progress`): seed 9 forge 793 s to 647 s and silver pick 2,246 s to 1,833 s. Seed 5 silver pick 2,106 s to 1,927 s, and its two drownings are gone. Seed 21 got slower (silver pick 1,637 s to 2,043 s, one fall). The bot is chaotic: any change to what Kin do moves its whole run, and seed 21 without Kin takes 2,269 s.
- **Not done.** There is no tool wear and no storage limit in the game, so "worn tools" became "better tools" and there is nothing to do about full storage. Kin do not fish or mark ore for the player yet.
## Arrivals
The owner wanted people to appear in a fun way instead of just being there.

- **Each arrival has its own moment.** The Cantor drops from the sky as an ember with a flip, lands on one knee and one fist, then stands. A guest does the same with a trail in their colour and their name. A newcomer Kin drops in a speckled pod that bounces, wobbles, cracks, and they pop out with dizzy stars. Someone cut from a Silk Cocoon makes it wobble and burst, then shakes like a wet dog. Taking the Lantern is a small hop.
- **The body never moves.** The sim keeps the person on the spot where they land and only holds their controls (or the Kin brain) for a moment. The fall is drawn, not simulated, so it can not pass through tiles or break them. The fall starts at most 14 tiles up and always below the first solid tile over the head, so under a roof it is short.
- **One event, one timeline.** `Fx::Arrive` carries the place, the start height, the fall time and any wait. Each screen draws, sounds and shakes from it on the same clock, so guests see what the host sees. The arrival state is `#[serde(skip)]` in `Ext`: loading mid-landing just shows them standing.
- **Short.** About 1 to 1.3 s. The Cantor can move from 0.08 s after landing, and running off cuts the stand-up short.
- **Gentle on the senses.** Flashes off removes the white-hot flash and dims sparks. Screen shake follows the setting and fades with distance. Sounds are quiet synth and clip layers with delays.
- **`Game::arrive(kin_id, style)` is the one hook.** New worlds call `arrive_start`. Respawn, invites, newcomers, cocoons and passing the Lantern call it. A network join calls it with the guest's Kin id and `Style::Guest`.

## Playing together over thin links (protocol 2)
The owner played on a v0.1.0 server in Singapore from Indonesia. It cost 40 KB/s per player, felt laggy, kicked him as "too slow to keep up" after a hiccup, said his own name was taken when he came back, and saved every two minutes with nobody on.

- **Send what changed, small.** v0.1.0 sent every Kin, creature and the Stores in full 20 times a second, and the whole game once a second. Now one frame per player per step carries only changes: places in fixed point (1/64 tile), a few bits per Kin or creature, those in sight only, far ones at half rate, and ground as changed tiles. The slow part goes every two seconds as byte patches of its pieces. Measured with two players on 127.0.0.1: 31.8 KB/s idle before, about 1.8 after; 33.7 walking before, about 2.2 after.
- **No acks.** TCP delivers every frame in order, so "last sent" is "last received". Deltas against it need no acknowledgement round trips. If we ever move to UDP this has to change.
- **Predict your own person, draw others in the past.** The client runs the same movement code the server does (`Game::predict`), numbered per tick; the server says which number it used last and where that left you. A wrong guess is rewound and replayed, and the jump on screen is eased over a few frames. Others are drawn 100 ms behind, between two updates, and coast briefly when one is late. Movement only: digging still waits for the server, since a wrong guess there would leave a hole the server never made.
- **Sessions, not names.** Joining gives a token. Coming back with it takes the old seat (same Kin, same pack) at once, even if the server has not noticed the old link died. Without it, a name is refused only while its owner is alive and heard from. Heartbeats both ways each second; 5 s of silence ends a link, and a seat is kept 60 s. The client reconnects by itself and says "Reconnecting...".
- **Backpressure, not kicks.** A player who falls behind is skipped for a step or two instead of let go; missed ground goes whole when they catch up.
- **An empty server sleeps.** No ticks, no timers, no saves unless something changed. Every wake-up comes from the event queue.
- **Players look like players.** Name tags in a player colour, and in the Kin panel a Player badge with "Tesbro, digging" instead of jobs, orders and "Idle". Orders to a Kin someone steers are refused by `Game::allowed`.
- **One colour per player.** Name tags, the Kin panel and the landing trail all use `guest_color` of the Kin, so a player is the same colour everywhere. A fresh join drops in for everyone, a reconnect only hops: a dropped link should not replay the big entrance.
- **Versions read plainly.** The greeting's protocol is read the way every version writes it, so a v0.1.0 client is told "Server is v0.2.0, you have v0.1.0." rather than "sent nonsense".

## Release notes

- **Every release explains itself.** `scripts/release-notes.py` groups Conventional Commit subjects since the last tag into New, Fixes, Faster and lighter, and Under the hood. Docs and tests are left out. A stable release compares with the last stable, so it lists everything its alphas brought.
- **Highlights by hand.** Commit subjects are for developers. `docs/releases/<tag>.md` holds a short player-facing summary that goes on top. The server repo uses the same script and folder.
- **No GitHub auto notes.** They only list pull requests, and work lands on `dev` without them, so they came out empty.

## Each Kin keeps their own pack

- **Leading a Kin hands you their things.** Before, the pack went with the Lantern, so a woodcutter's axe vanished the moment you led them. Now their tool, weapon and garb go to your hands and their stashed pack becomes yours. Letting go leaves your pack with the Kin you were, and the tool in hand and first weapon become their gear again.
- **Packs are saved in `Ext::packs`** by Kin id, so no saved layout changes. Packs of Kin who are gone go to the Stores at dawn.
- **A fall is different.** When the one you steer falls, the pack still goes with the Lantern and the heir's things are added. Losing everything on a fall would be too harsh.
- **Lead works online.** Guests may take any standing colony Kin nobody steers. Tab and Alt+click now go to the server instead of the local copy, and the server tells everyone the new seats.

## People move like people (gfx/anim.rs)

- **Presentation only.** `Effects::watch` reads the game once a tick and keeps its own memory per person (`Fig`): when they last struck, how hard they landed, how long they have stood about. It never writes to the game, and it saves nothing, so saves and the network are untouched and a test checks the game runs byte for byte the same with it.
- **Blows are drawn backwards from the hit.** The simulation lands a blow the instant it is made, so the picture cannot wind up first without delaying it. Instead the impact frame comes first and is held two frames (the hit-stop), the tool head squashes, a pale streak shows the arc it came through, it recoils, and then winds up for the next blow, ready just before it is due. The gap between blows is measured, so slow and fast tools both fit.
- **Each tool its own swing.** Pick over the shoulder and into the block, axe from right overhead, shovel low and heaved up, hammer short taps, blades slash down then back up, spear thrusts. Bare hands jab with alternate fists, the other one up as a guard. A blow that glances off something too hard makes the hand sting.
- **Chips say what it is.** Wood chips, stone grit and sparks, clods and dust from earth, glints from crystal, a clank and two sparks off what is too hard. Chosen from the tile's tool and timbre in the data, not a list of names.
- **A hard landing sits you down but never holds you.** From about eight tiles: a bump on the bottom, stars, a rub of the head, up again in 0.75 s. The controls are never held, not even the 0.25 s allowed: holding a direction gets up at once, the sit easing out by 0.25 s. Holding control would have meant new state in the simulation and in the network's motion, for a pause players feel as lag.
- **Life between jobs.** Blinks, a look round, a stretch, a scratch of the head, a yawn at night, a shiver in the cold, a wiped brow in the heat or after long work. Kin sit at the fire, stir pots, tap at benches, kneel to plant, eat, chat, carry loads home overhead or on a shoulder, reach out when down, cheer when something is crafted or a raid ends, and wave at you when you come back after a while away.
- **Kept small and gentle.** No allocation per frame, a few particles per blow, Flashes off dims sparks and streaks, shake follows its setting. Creatures squash when hit.
## Followers walk, the Saga goes

- **Nobody is pulled across the mountain.** A follower more than 34 tiles away used to vanish and appear beside you. Now they always walk, with a wider route search the farther they are. With no way on foot they lay platforms up or dig through, as they do to get home. After about ten seconds without a way they say so once ("X cannot reach you") and keep looking, less often.
- **Dying no longer drags followers home.** They walk back after you.
- **Journeys still bring followers along**, now with a small hop so you see them arrive.
- **The Saga panel (J) and its text export are gone.** The owner found it unimportant. The chronicle stays, since Kin memories and events use it.

## A guest plays like a player alone

- **Own blows show at once.** A guest used to see no swing until the server corrected their place, and then the arm froze mid-swing (the replay put back the server's swing, and nothing ran it down). That was the huge, odd pickaxe. Now the client runs its own swing timer (`Game::predict_work`): the swing, the spark, the sound and the crack show on the tick of the click. The server's copy of each blow is left out when it comes, so nothing is heard twice. Blocks still break only when the server says.
- **Effects go to their owner.** `Game::as_person` marks what each person did or suffered, and `net::heard_by` routes by it: pickups, panels and words like "Too hard" to their owner, a hurt shake to whoever was hurt, a world shake to everyone, and only your own blows count as `mine`. The server and the test loopback share the rule.
- **The world treats guests like the first Lantern.** Creatures hunt and hurt them, stay and spawn around them, falling trees, rubble, fire and shockwaves hit them, drops fly to them, helpers bring them food and keep them company, and a Kin a guest asks to follow keeps up with that guest. Each guest has their own fishing line.
- **Protocol 3.** Each step also carries cracks in sight, the trees coming down (each side swings them between) and one's own fishing line. Before, cracks never showed online, and trees only showed every two seconds, frozen.
- **`net::loopback`** runs a server and a guest in one process without sockets, so tests compare a guest's screen with a world of one.

## Renown, not songs

- **No singing anywhere.** The owner asked for songs to go. Deeds, weaving, carried songs, the Homeward Hymn, sung bells and the Singer voice are gone. What happens still goes in the chronicle as a tale (`sim/tales.rs`), which Kin memories and events read.
- **Renown is the progression.** Goals in `assets/data/renown.ron` give points. A level brings one newcomer, one more Kin in the cap and a choice of three perks. Perks replace song powers with the same kinds of boon (dig, hit, health, mending, crops, light, luck, speed, thrift, quiet, cooking, crafting), so the balance work done for powers still holds. Data over code: goals, levels and perks are all in the file.
- **A newcomer needs a free bed in a room.** That makes building homes the gate for growth, not food or a button. They walk in from the hill, or out of a tunnel when the bed is deep, so you see them arrive.
- **Seal keys.** A layer opens with a key made at the Forge from the riches of the layer above, set in the shrine and held. It keeps the siege and the Warden, which players liked, and drops the theme and power puzzle, which they did not.
- **Saves.** `Game`, `Player`, `Kin` and `World` keep their layout: old fields stay and are ignored (`deeds`, the song list, `Player::hymn` now `home_t` with `serde(rename)`). Renown, `raid_at` and the rest live in `Ext` with `serde(default)`. Old Kin traits and tasks keep their variant order with new names. A v0.1 save and a song-era save (`tests/saves/v3_songs.cav`) load and play two days in `tests/old_saves.rs`.
- **Protocol 4.** Renown, perks and the offer are server state. Only the host chooses a perk: a guest's `Cmd::Perk` is dropped on the server, and each `Seat` now says who the host is so a guest's screen shows the offer without buttons. Rooms are never sent: each side finds them from its own copy of the world.

## Homes anywhere

- **Rooms by flood fill.** From each piece of furniture the open space around it is filled, up to 240 tiles. Closed, with a way in and a light, it is a room. Doors, ladders, ropes and platforms in its edge count as the way in and close it. Rooms are found again only around changed tiles, every 20 ticks, so a big colony costs little.
- **One Stores, many doors.** The Stores stay one shared pool. The first campfire and every Storeroom reach it, and Kin use the nearest. Separate stocks per room would make hauling a chore and break every recipe that reads the Stores.
- **The Hearth is the first campfire.** It stays a place so old saves keep it. Kin with no home sleep around the nearest campfire. You wake at your own bed, else the nearest campfire, else the first one.
- **Kin live where their bed is.** Home is a bed in a room. They look for work and wander around it, and survey for digging around every outpost too, so Kin who live deep work deep.
- **Raids go for rooms.** A raid picks a storeroom or a bedroom near the surface on its side, else the first campfire. The target is in `Ext::raid_at`, since the old raid struct is in old saves.
- **Nobody stands about.** With nothing asked of them, Kin gather raw things that are short, near where they are and in the light, then put torches up in the dark. Before this they stood or strolled about a third of the day.
