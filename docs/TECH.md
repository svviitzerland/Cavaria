# Technical design

## Start here
- `cargo run --release` starts the game, `sh scripts/quick-tests.sh` runs the quick tests, `cargo test --release` every test (before a release). `CAVARIA_DATA` names another data folder, so a try never touches real saves.
- `cargo run --release -- shot <scenario> out.png <seed> 1280x720` draws any scene to a file without a window. This is the quickest way to see a change.
- The server is its own repository, `Cavaria-Server`, expected beside this one. It builds this crate with `default-features = false`: the simulation, saves and the protocol, nothing else.
- Numbers, names and lines of text are in `assets/data/*.ron`. Look there before looking in the code.
- One tick is `Game::step` in `sim/game.rs`, one frame of the client is in `client.rs`, one frame of the picture starts in `gfx/renderer.rs` and `gfx/scene.rs`.
- Why something is the way it is: [DECISIONS.md](DECISIONS.md). The rules as players meet them: [DESIGN.md](DESIGN.md).

## Engine choice
| Option | For | Against |
|---|---|---|
| Bevy 0.20 | Ecosystem, ECS | Breaking changes every few months, long compiles, a custom deferred 2D lighting path still has to be written |
| macroquad 0.4 | Simple, fast builds | OpenGL on macOS, no multi-target rendering, hard to render without a window |
| **wgpu 31 + winit 0.30 (chosen)** | Native Metal/Vulkan/DX12, full control of lighting, *renders to PNG without a window* so the game can be tested automatically | More code to own |

Audio goes through our own mixer on cpal 0.18: recorded clips (IMA ADPCM WAVs built into the binary, decoded at startup by `src/audio/adpcm.rs` and made kinder to the ear by `src/audio/soften.rs`), ambience loops, and synth voices for magic and chimes. The score is played by a band of our own, some seconds ahead on its own thread (`src/audio/score.rs`), and reaches the mixer through a lock-free ring.

## Structure
- `sim/`: the whole game, no graphics or audio. Fixed 60 Hz, deterministic, unit tested. Plain vectors of structs, no ECS: entity counts are in the hundreds.
- `gfx/`: renderer, procedural atlas, lighting, scene drawing, particles.
- `audio/`: recorded clips, ambience, synth voices, reverb, and the score with the director that decides which piece plays when.
- `net/`: messages, framing, the player's side of a connection, and a server and a guest in one process for tests.
- `ui/`: immediate-mode widgets, HUD, panels.
- `app.rs`: window and input. `client.rs`: screens, the world being played, the network. `shot.rs` and `shot/`: headless scenarios that write PNGs, and WAVs of what a player hears. `wiki.rs`: the numbers the site shows.
- `assets/data/*.ron`: tiles, items, recipes, creatures, traits, goals, events, biomes. Embedded in the binary and validated by tests.

Where to look inside `sim/`:

| Subject | Files |
|---|---|
| Tiles, regions, world generation, caves | `world.rs`, `worldgen.rs`, `landforms.rs`, `strata.rs`, `deep.rs` |
| People: the player, bodies, feelings, illness | `player.rs`, `body.rs`, `life.rs`, `social.rs`, `ails.rs`, `passing.rs` |
| The Kin: choosing work, routes, homes, trips | `kin.rs`, `brain.rs`, `path.rs`, `reach.rs`, `build.rs`, `stock.rs`, `trek.rs`, `aims.rs`, `mind.rs` |
| Creatures, raids, seals, renown | `mobs.rs`, `threat.rs`, `siege.rs`, `goals.rs`, `renown.rs`, `director.rs` |
| Saving and guests | `save.rs`, `colony.rs`, `guests.rs` |

The sim talks outwards only through a queue of `Fx` events; the client talks inwards only through an `Input` struct and `Command`s.

Typed lines are one of these commands (`Cmd::Say`). `sim/words.rs` reads them with the table in `assets/data/commands.ron`, `sim/orders.rs` has one function for each row, `sim/talk.rs` says who hears what. `Game::help_typing` gives what fits at the caret from the same reader, so a screen offers only what is then understood. Answers and words come back as `Fx::Answer` and `Fx::Said`, each owned by the one person it is for. A server says who plays with `Game::seat_voices`, types with `Game::console` and does what is left in `Ext::talk.asks`: send somebody away, name a keeper, save, stop, write to its log.
On the screen all of it is `ui/line.rs`: the open line (caret, what was sent before, what fits, mistakes from `Game::fault`), and the words that come and go. `client.rs` hands it the keys and nothing else gets them meanwhile. What the Kin make of it is `sim/hear.rs` with `assets/data/heard.ron`, played by the stage (`Kind::Direct` scenes).

## Threads
The simulation and the drawing run on the main thread. A server has no drawing. Everything else is made to the side and handed over, and nothing of it decides anything in the game:
- the world generator may make regions on several cores (`sim/worldgen.rs`),
- `gfx/stones.rs` paints rock and earth once at startup, on all cores, and the recordings are softened the same way,
- one thread paints the land behind (`gfx/backdrop.rs`), one paints trees (`gfx/flora/grove.rs`),
- the band plays ahead on the `score` thread, and the sound device has its own,
- a connection to a server reads and writes on threads of its own (`net/remote.rs`),
- the menu makes or reads a world on a thread behind the loading screen.

## Frame
1. CPU flood-fill light (RGB, tile resolution, view plus margin).
2. G-buffer at art resolution: albedo, normal + ore mask, emissive.
3. Near picture at art resolution: light sampled bicubically, normals lit from the light gradient, contact shadow, water, weather, echo rings. It goes into two targets, its own light and how much of what lies behind comes through.
4. Far layers at art resolution, each into a picture of its own at a whole pixel offset: the land behind, clouds, the sky, the far views below the ground (`gfx/backdrop.rs` plans, `gfx/layers.rs` draws). Only the rows on which something of a layer can be seen are drawn and looked up (`Light::behind`, `Lay::rows`).
5. Bloom chain, then everything is put together at window resolution, each picture with the rest of its own offset. Grade, Hush desaturation.
6. UI at native resolution.

The land behind is painted by code (`gfx/vista.rs` and `gfx/vista/`). Dice set by the seed, the land and the stretch draw a plan: which horizon, which rock, which trees, where water runs. The plan is then painted as five strips of 2048 by 320 pixels, and the sky gets three strips of clouds. That happens on a thread of its own, in about a third of a second for each strip. What was painted waits packed for the next time. `assets/data/sky.ron` holds the light of every hour. The menus show the same land in small (`gfx/glimpse.rs`).

The ground is one quad a tile, and one more for each neighbour of another material that reaches into it. `gfx/stones.rs` paints rock and earth at startup on all cores, each a height field of 128 by 128 pixels that joins with itself, shaded from that height. `gfx/ground.rs` picks the part of the picture for each tile and packs what lies around it into 24 bits. `ground()` in `sprite.wgsl` makes the outline, the borders, the round corners and the edge light from those bits, so no shape is kept on the atlas. What people build is painted in `gfx/terrain.rs`. The quads of a tile are kept from one frame to the next (`Ground::tend`): only what has changed, and what comes into view, is laid anew. The shader works out as little for a pixel as it can: slow changes of tone come from the corners of a tile, and the noise that bends an outline lies ready as the first picture of the atlas (`stones::grain`).

Trees are painted while the game runs (`gfx/flora/`), each a picture of its own, on a thread and some 26 tiles before it comes into view. `grow.rs` grows the wood and the clumps of leaves, `wood.rs` and `leaves.rs` paint them, `grove.rs` keeps the pictures on 768 rows below the atlas (12 MB on the GPU, whatever the wood) and throws out the farthest. The sprite shader moves them in the wind and turns their light with the hour. `assets/data/trees.ron` lists the kinds, the groups they stand in and what the year has done to them in each land. `cavaria shot grove` shows a row of them for every land, `cavaria shot perf parts` measures them.

Ice is no sprite. `gfx/ice.rs` works out for every column of pixels in the light map where the sheet begins and ends, how old it is, and what lies and floats there: a smooth line through the columns of tiles around it, which follows the game a moment later so that nothing jumps. That map of three rows goes to the GPU with the light, and `ice.wgsl` paints the ice in the near picture, over the water and whatever swims in it. `shot ice:<what>` writes it frame by frame (grow, thaw, crack, hole, cut, bore, fire). `gfx/pool.rs` draws the weeds and the shadows of fish.

The top of the ground is painted tile by tile when it comes near or changes. `turf.rs` in `gfx/flora/` reads how each tile lies (`Sod`) and keeps the pictures on 572 rows below those of the trees (9 MB on the GPU, 704 tiles). `sod.rs` paints the edge, the soil under it and loose ground, `herbs.rs` the plants. A picture has two parts: what stands behind people, and the edge in front. It holds eight art pixels more on each side than its tile, so the wind can blow a blade over the border. Every dice is taken from the column in the world, never from a running count. `assets/data/turf.ron` says for each land what the ground is like and what grows there.

The camera (`gfx/camera.rs`) is one rule, worked out exactly for the length of each frame, so it does the same at any frame rate. It knows where the body is, whether it has footing, how fast it falls and how far away the ground is. `shot glide` writes every frame of a pan and a jump.

Light on top of the near picture is a layer of its own, the glow layer. A sprite there can also cover (`Look.white`): it hides what is behind it and holds the far land back by as much, because the far land is added last and would shine through. Souls and everything of a farewell that is half gone are drawn there.

Lying people and souls are pictures written as letters, one a pixel (`gfx/rest.rs`). The letters take the colours of the person. All parts go on one small sheet, then the sheet gets its outline and is drawn in runs of one colour. A farewell is one effect of the simulation with a clock and a seed. The simulation decides what stays (`sim/passing.rs`, `assets/data/passing.ron`), the client works out every picture from the clock alone (`gfx/passing.rs`). `cavaria shot death:<place>` writes a strip of one.

## Targets
60 fps at 1440p on an integrated GPU. Simulation under 2 ms, light under 1 ms, scene building under 2 ms per frame. World generation under 2 s. Saves under 1 MB and 100 ms.

`cavaria shot perf clock <scene>` times the ticks and the frames of one scene and prints one line of a table, so two versions can be laid side by side. `list` names the scenes, and `road` walks 64,000 tiles and watches the memory.

## Films
`src/shot/film.rs` plays a script take by take with the studio of the screenshots: the world steps, the script holds everybody to their marks (`Play::hold`), and what they act is handed to the figures as `Life::staged`, which is drawn instead of whatever they would do by themselves. Outside of a film that list is empty. Pictures go as raw pixels straight into `ffmpeg`, sound through the game's own mixer into a file. Every scene is a part of its own, so scenes can be made side by side and joined. `film/set.rs` finds and evens the places, `film/things.rs` draws what no simulation brings on the beat (a ball of snow, a hat without a head, the pictures of `art.ron`). While a film is made the frame remembers where everybody has their head and hands (`Frame::stands`, only with `Life::filmed`), so that these things sit right. Creatures are put where the script has them every tick and think nothing. A farewell is the game's own `Rite` with its moments set to beats.

## The year
- `sim/season.rs` works out `World::now` every 10 ticks: the season, the length of the day, the odds of rain, how fast things grow, and for each land the warmth of the air and the frost in its water. It is a pure function of the seed and the time, so guests work it out themselves and nothing of it is saved. The curves are data (`assets/data/seasons.ron`): twelve values a year with a smooth line between them.
- `sim/clime.rs` answers how warm a spot is and what the sky brings there. `sim/growth.rs` says what grows, how fast, and what the frost takes.
- `sim/feel.rs` says what that does to people: how cold or hot everybody is, what they wear against it, and when Kin go to a fire or into the shade. Each person is looked at once a second, and only the tiles round about them.
- `sim/ready.rs` counts the days ahead on which nothing grows and holds what follows from them: the harvest before the frost, holes in roofs, what the Kin say about it, the news and the chronicle. How much more is wanted is in `sim/stock.rs`, the numbers and the lines are in `kin.ron`.
- `sim/waters.rs` finds the place of each water from the seed alone and shapes its banks into the ground line, before anything else is dug.
- `gfx/year.rs` turns this into what the painters want: four numbers for the woods and for the grass of each land, and how much of what falls is snow, eased over a few seconds. `gfx/cover.rs` writes into the tile map where snow lies, `cover.wgsl` draws it. It keeps the steps in the snow too, on each client for itself.
- `gfx/moments.rs` works out how much there is of each moment of the year (`Moment::at`, a pure function of the world) and lets leaves, petals and fireflies move on this one screen. Its numbers are in `assets/data/moments.ron`. The far land carries under each leaf that falls what shows without it (`Falls` in `gfx/vista/brush.rs`, read by `far.wgsl` and `gfx/glimpse.rs`).
- `cavaria shot <scene> out.png <seed> <size> day=21.4` takes any scene on a day of the year, the fraction is the hour. `cavaria shot year` or `year:<land>` shows one place on twelve days. `cavaria shot moment:<name>` takes six pictures of a moment, some seconds apart: blossom, leaves, fireflies, heat, blizzard or lights. `moment:coats` shows who changes their coat. `life:ready:<field|roof|coat|wood|home>` lets a colony live through the last days of autumn and follows whoever is the first at it, and `ui:news day=14` is what the next morning tells the player.
- `sim/icefish.rs` is what the ice adds to fishing. How wide the hole is, where the next one lies and how a float slides follow from the ground, so every screen works them out by itself. Only who has come to the bait is sent, one number with the line.
- `sim/ice.rs` looks at two columns of every region in memory each tick and moves each one step towards the ice it should have. Ground that comes into memory is brought up to the day at once.

## Saves
One file for each world: `CAVR`, the version (2), then lz4 of these parts:
1. `Game` in postcard: the world's rules state, the player, the Kin,
2. the regions of band 0,
3. `Ext` as named RON fields (`sim/colony.rs`): everything added since the first saves. That is the colony (raids, gear, renown, rooms, mind, guests and seats, temper, waystones), the life of the Kin (`Ext::life`: bodies, illness, feelings, scenes, asks, stones, catches), the year (`Ext::year`: when it began, snow, holes in the ice), chat (`Ext::talk`) and more. A field can be skipped from the save and rebuilt on load,
4. all further ground (`Far`): packed regions and the changes to ground the seed can make again,
5. the number of the world generator.

It is written to a temporary file and renamed. Autosave every morning and when the pause menu opens.

## What must stay the same
- **Old saves open and play on.** Never change the postcard layout of `Game`, `Player`, `Kin` or `World`, nor the order of an enum that is saved. New saved state goes in `Ext` with `#[serde(default)]`. New tiles, items, creatures, effects, sounds and commands go at the end of their list. `tests/first_release.rs` and `tests/old_save.rs` open real old saves.
- **The same seed makes the same ground,** on every machine, whatever is loaded. A save holds the generator's number, and `land_of_this_generator_never_changes` compares the ground with `tests/fixtures/`.
- **The network** (`net/mod.rs`): versions may differ within limits. Read `docs/NETWORK.md` before changing a message or adding a tile, item, effect or command.
- **The simulation decides, every player sees the same.** What only one screen does (pictures, sound, camera) never feeds back into it.
- **The game thinks in English.** Text is translated only as it is drawn (`ui/lang.rs`, `assets/lang/*.ron`). Lines with variables go through `Lang::fill`, what the simulation says through `Lang::said`.
- **Bandwidth stays at a few KB/s for each player.** The server's `two_players` test prints it.

## Measuring speed
- `cavaria shot perf` times world making, saving, the ticks of a busy colony and the CPU side of drawing, and prints a checksum of the world, so a faster build is shown to play the same game.
- `cavaria shot perf parts` times only the new parts (trees among them), `perf year` the year, `perf mem` the memory.
- `cargo test --release bench_ -- --ignored --nocapture` runs `bench_regions` (making ground) and `bench_kin_thinking` (route searches).
- F3 in the game shows the frame rate and the CPU time of a frame.
