# Decisions
What the game does and why. Numbers come from the tests and benches named beside them.

## Foundations
| # | Decision | Why |
|---|---|---|
| 1 | Concept: the Listening Mountain | See DESIGN.md |
| 2 | wgpu + winit + cpal, no engine | Control over lighting and windowless rendering for self-testing; see TECH.md |
| 3 | No ECS | Hundreds of entities; plain structs are easier to save, test and read |
| 4 | Art is painted by code | Coherent style and no licence risk |
| 5 | Physical sounds are real CC0/CC-BY recordings, synth only for magic | Earth must sound like earth |
| 6 | Player has no hunger, tools have no durability | Both are commonly called chores |
| 7 | Kin can climb any wall | Removes the main cause of stuck colonists |
| 8 | Stations are single-tile objects with larger sprites | Much simpler placement, saving and pathing |
| 9 | Panels pause the world, planning does not | Reading recipes should not be punished; marking work is part of play |
| 10 | Interface scales in half steps, world in whole steps | Keeps the pixel font and art crisp |
| 11 | Balance is checked by bots in the test suite | Difficulty spikes show up as failing tests |
| 12 | Kin may discover places on their own | Makes the colony a source of wonder, and shows on the map |
| 13 | Smallest window is 1180 x 700 | Panels need the room; smaller text would be unreadable |
| 14 | The world is endless in every direction, in 200 x 800 regions generated per region from the seed | No walls; regions are deterministic and order-independent, so travel never changes what is found |
| 15 | Far regions fold into compressed memory, not files | Saves stay one atomic file; a region is about 20 KB folded |
| 16 | Tool classes with a hand fallback | Different materials need different tools; nothing is impossible except stone by hand |
| 17 | Trees fall as one body and drop all their wood on landing | Vanishing trees read as a bug |
| 18 | A press is held until the world steps | On fast screens half the frames have no step, and presses would be lost |
| 19 | Clans trade by tally and trust, never by currency | Keeps barter readable and makes trust the thing you earn |
| 20 | Alerts are a few words with an icon; the HUD decides their kind | The sim says title, body and colour; a tested classifier in hud.rs picks danger, discovery, colony or info, and the full text waits behind a hover |
| 21 | One right column: an icon rail at the screen edge, the next goals | Forecasts show only when a day or less away; a goal's how-to opens on hover |
| 22 | Teach with contextual key prompts, not text | A key cap and two to four words over the thing, gone once done. Data in hints.ron, learned ids in `Ext` |
| 23 | Hands craft in a pouch in the pack; each station has a view of its own | A station should feel like that station, and the few hand recipes are one click away |
| 24 | Station makes take 0.9 s; hand makes are instant | The blow, sparks and sound make a make feel earned; nothing is spent until it ends |
| 25 | Kin fill station orders from the Stores through the Cook job | Reuses cooking and priorities; orders sit in `Ext.work` |
| 26 | Multiplayer through an authoritative dedicated server in its own repository (Cavaria-Server) | The world is too large and lively to keep identical on several machines; see "Playing together" |
| 27 | The wiki is static files fed by data the game exports itself | No build step or framework, and the numbers cannot drift from the rules |
| 28 | Kin solve their own blockers: make missing tools, light the dark, mend raid damage, keep stock lines, replant | A colony should look after itself; player orders still come first |
| 29 | The land around home is surveyed into short lists every 5 s | Choosing a chore reads a few spots instead of scanning thousands of tiles |
| 30 | The site opens in English, dark only, with the game's pixel font for headings; Indonesian loads only when picked | English reaches more players, and English readers download no translation |

## Saves
- **One file per world.** `CAVR`, a version, then lz4 of: the `Game` (postcard), the regions of band 0 (`Parts`), `Ext` as named fields (RON), all further ground (`Far`), and the number of the generator. Written to a temporary file and renamed, so a crash never damages a save. Autosave every morning and on opening the pause menu.
- **Version 2.** Version 1 is v0.1.0 and ends after `Ext`. It still opens. `Game`, `Player`, `Kin` and `World` keep their postcard layout. New saved state goes in `Ext` (`src/sim/colony.rs`) with `#[serde(default)]`, so adding a field never breaks a save. If `Ext` cannot be read the colony extras start fresh rather than losing the world.
- **A fall starts where a save is opened.** How far somebody had fallen is not in the file. It read as a fall from the top of the world, 250 harm on the first landing, so opening a world could kill the Lantern on its first tick, and on a server the host.
- **A world from a newer version says so.** It shows in the world list as "This world was saved by a newer version. Update Cavaria to open it." A damaged one is shown as damaged. Neither opens and neither is ever overwritten: a new world goes to a free slot. Deleting it is the player's choice. `tests/newer_world.rs` checks this through the real menu.
- **A save holds the number of its generator** (`worldgen::GENERATOR`). Far land is kept as the changes made to what the seed makes of it, so other ground from the same seed would bring all of it back wrong. `land_of_this_generator_never_changes` compares the ground with `tests/fixtures/generator-1-land.txt`. To change ground once a release has the number: raise it, keep the old ground for worlds with the old number, keep the old file for its test, and add a new one. Before that: delete the file and write it again with `WRITE_LAND=1`.

## Balance
`balance_of_progress` is a bot that plays from bare hands to a Chimesilver Pick through real inputs (three seeds, raids and Hush Tides off). It asserts these windows, in minutes: Workbench 0.6 to 4, flint tools 4 to 10, copper pick 11 to 24, silver pick 24 to 55.

- **Tools:** each tier is 1.7 times faster: wood 0.55, flint 1.0, copper 1.7, silver 2.9, steel 4.9, ember 8, heart 13. Bare hands: 0.18 on wood and 0.3 on earth, and nothing on stone.
- **Hardness:** each layer's stone takes about 1 s with that layer's pick (stone 1.5, chimestone 3.6, drownstone 5.5, emberrock 8.5, hushstone 14). The first ore of a tier takes about 3 s with the least pick that can cut it (copper 3.0, silver 6.5, deepsteel 9.5, emberglass 16, heartstone 26). A trunk takes about 22 s by hand.
- **The first workbench:** alone nobody has it in less than a minute. The Kin fell trees from the first moment on, and that help is meant. In 30 worlds the player had it after 69 seconds in the middle, 13 sooner than with Kin who waited for orders. In three of them the wood of the Kin was at the fire before a second tree was needed, and it took 40 to 44 seconds. So the window begins at 0.6 minutes. It was 0.75.
- **Costs:** Workbench 12 planks + 4 wood. Flint pick 14 stone, 4 wood, 4 fibre. Forge 40 stone, 14 clay, 6 coal. A silver bar is 4 ore. From silver up, tools need the bars of the tier below and something from another layer.
- **Scarcity:** a tree gives two logs in three. Metal ore never lies within 24 tiles of the grass. The home copper seam is 28+ deep. Torches cost resin or coal. Fresh food loses a sixth each dawn.
- **Raids:** Dimmers are thieves. When a raid ends, Kin they knocked down near home get back up, so an undefended colony loses Stores, not everyone. A raid that has beaten everybody ends at once. It used to go on, and a colony whose player stood by was gone for good in one afternoon.
- **Seals:** `balance_of_seals` holds each shrine with a plain bot and the right gear. It must win at least half its fights on every layer. The last two are the hard ones: 42 and 45 of 48 worlds are won, up from 35 and 39 before followers fought at arm's length and held the shrine. Any eight in a row may still give far fewer, so these two are fought in 48 worlds, the others in 8.
- **Beasts:** `balance_of_beasts` fights each lured beast six times with copper or silver. The bot must win at least half, and every beast has to bring it below half its health.

## Depth and distance
- **Bands, not taller regions.** The world is a grid of regions, (column, band), each 200 x 800. Band 0 is exactly the 800 rows of v0.1.0, so its saves need no change. Bands below are the deep, bands above are the sky. A tile lookup is two divisions and two indexes: route searches cost the same per tile as before (about 0.45 us with `bench_kin_thinking`).
- **The limit is 1,048,576 tiles from the origin, each way.** There, 32-bit positions are still exact to a sixteenth of a tile, which is one art pixel. The world stops at that edge in all four directions. The wire format reaches twice as far. `far_places_are_as_solid_as_home` checks ground, movement and saves out there.
- **Memory is bounded.** Only ground near people is whole. The last 64 regions visited are kept packed, and older ones are kept as the changes made to them, on top of what the seed makes again. A region nobody changed costs nothing.
- **Old worlds stay old.** A world whose last layer ends within 800 rows was made by v0.1.0. It keeps its layers and generator there, and new ground starts under its last seal. `tests/first_release.rs` opens real v0.1.0 saves.
- **The generator has a sine of its own** (`rng::sine`). Machines round the system's one differently, and a guest makes the same ground from the seed as the server.
- **Ground is made in one pass that works out only what it needs.** Nearly all the time goes into noise, and what a cave takes away needs no rock. A region took 45% longer to make than in v0.1.0 and now takes less. `bench_regions` prints the times and a checksum of the ground.
- **What belongs to one kind of land draws from a random source of its own** (`worldgen::rolls`), after everything every land draws. So it moves nothing elsewhere: when the fens got their pools, not one tile outside a fen changed.
- **The fens are wet.** Each pool lies within one region, level with its lowest bank and on a bed of clay, so it is at rest from the start and never leaks over a border. Lakes and rivers lie among the pools, and no pool is dug into their banks. Only reeds root in water, and only in the shallows. In v0.1.0 trees stood in it.
- **Narrow ways have rock close behind them, roomy caverns a far view** (`deep.wgsl`, `Light::rooms`). So a way through stays easy to read and a great hall feels deep. Each biome has a view of its own, and all of it is darker than what moves in front.
- **The rock behind belongs to the world.** It moves exactly with the tiles, or it seems to swim. It is broken into blocks that lean this way and that and catch the light of a lamp, and the far view opens along their joints (`rock.wgsl`). A smooth wash of colour looked like card.
- **Nothing level, nothing cut off below.** Floors and roofs of the far views rise and sink, and what hangs from one storey goes on into the next. A straight line across a cavern gives the drawing away.
- **Each hollow knows its own sleeper** (`Ext::dens`). Two hollows close together used to share one, and the second looked empty.
- **Thicker layers in new worlds,** 260 to 400 tiles each against 136 to 152 before, because reaching the bottom was too quick. Caves close to home are calmer and the home copper seam is four tiles deeper, so the first hour is unchanged. Chasms and caverns are low in the upper layers and reach full size about 900 rows down: with full ones the progress bot died of falls in the second layer.
- **A line, not a curve.** Creatures, rock and finds in the Below grow by the same step every stratum. A power law outruns any gear in the end, or needs numbers nobody can read. With a line, one temper a stratum keeps a fight at 1.8 blows and 9 to 18 bites from stratum 1 to 5,000. `depth_tests` checks it.
- **Tempering belongs to a kind of item, colony-wide** (`Ext::temper`, by item name). Items in packs, Stores, Kin hands and drops have no data of their own, and a level per item would change the saved layout and every message. So it follows the item everywhere for free.
- **Dealt, not rolled.** Biomes and twists are dealt from a shuffled pack in hands of three, so neither comes back within four strata.
- **Nothing ends a world.** `Game.ended` stays in the save layout and is always cleared. The last seal is a big moment and then a way down.
- **A wipe costs people, not the world.** After 14 s (`anew::LULL`, so a farewell can play) a wanderer takes the Lantern with flint tools and food. Two calm days and later raids make a second wipe right after unlikely.
- **Lost Kin go home, not to the nearest fire.** A Kin that fails to find a way home six times is brought to its own bed or the first campfire. The nearest fire was sometimes an old camp at the bottom of the same hole. The count is kept apart from `work`, which any chat resets.
- **Kin do not claim beds in huts nobody has found, nor in a Hold.** They walked 400 tiles to sleep there. With both fixes the colony is idle 21% of the day, against 27% in v0.1.0.
- **A Hold's houses are never the colony's rooms, and a hut or a ruin counts only once found.** In v0.1.0 the two houses of the nearest Hold counted from the first day. They met three goals nobody had worked for and brought two newcomers to beds 400 tiles away.
- **Kin flee home sideways or up, never down, and lay platforms only from a spot where they can stop.** Both faults were in v0.1.0 too. Fleeing Kin ran 50 rows down a cave mouth. Builders stopped at a corner, fell, climbed back and tried again for days, and nobody was left to defend home.
- **Nothing great opens within 120 tiles of home above row 230.**
- **Heat, weather and looks of a land are asked in one place.** `src/sim/clime.rs` says how warm a spot is and what falls there, and the seasons come in there.

## The year
- **Everything follows from the day count and one saved number.** The save keeps the day the first year began. Season, warmth, odd days and the frost in the water are worked out from it and the seed (`src/sim/season.rs`), so guests need nothing more sent, and land that was folded away agrees with land somebody watched. Counting on from the last hour and counting afresh give the same bits, and a test holds them to it.
- **New worlds and old saves both begin early in spring.** A v0.1.0 world has 18 days until its first winter instead of waking up in one.
- **Six days a season.** A year is 24 days, about four hours of play. Shorter, and nobody has time to prepare for winter. Longer, and many never see one.
- **Night falls at one hour for the whole of a day.** A dusk that creeps along a little every minute looks no better, and the Hush Tide and the news of the night wait for the moment of dusk. A moment that moves can be missed, or met twice.
- **Plants rest in the cold, they do not die.** Losing a field overnight would punish people for being away. Five rows down or in a room with a light nothing changes all year, so there is always an answer, and it is building. Snow country starts late and stops early, but it feeds a newcomer: in the first draft nothing grew there before the fifth day, and the Kin were far out for food when the first Hush Tide came.
- **Snow is one number per land.** It is drawn over the ground and is not a tile, so a snowfall changes nothing anybody built on and costs next to no bandwidth. Snow country keeps its real snow.
- **Mushrooms stand in patches,** the same ones for a whole autumn. The first draft let them grow under every tree, and a wood turned into a carpet of food.
- **`Year.still` holds a world without seasons,** so a colony can be measured with and without a winter on the same land.
- **New worlds have open water, old ones keep their land.** v0.1.0 made none on the surface. Now there is, beside the pools of the fens, at most one water in every 260 columns, from the seed alone: a pond near every home, a lake on one side of it, then rivers, warm springs and far out a sea (`src/sim/waters.rs`). Every region draws its own part of the same lake.
- **Ice is the water it was made of.** A frozen tile keeps the exact amount it took, and `World::put` pours it back whenever the ice becomes anything else. So no winter, pick or fire makes a lake smaller, and a test counts every drop over thirty years.
- **The ice follows the calendar, not its own past.** How thick it should be is worked out from the frost of the land and the shape of the water. Ground that comes back into memory is brought up to the day at once. Only openings people made are remembered, with the time they were last clear.
- **The calendar never drops anyone and never shuts anyone in.** No ice forms in a tile somebody is in, and none goes or turns thin under somebody's feet. Only weight, tools and fires open ice under a person, and thin ice always creaks first. From below a head breaks through in a third of a second for a skin, and a second for every solid row. Kin under the ice swim up and do the same.
- **Less than half a tile of water on top freezes into the tile under it,** so ice does not stand higher than the water did. That bit of water also stops at the edge of ice that did so. Before, it ran out over the ice, and the ice depended on which column was first.
- **A line keeps the hole it runs through open,** not the water over the fish. What bites in a hole fights under the ice, below all of its rows, and comes up only in the hole.
- **Under a roof open water stays open.** A boathouse is worth building, and a hut put up on the ice does not melt it.
- **Anything breaks ice, each thing at its own pace** (`Game::blow`), because a hole in the ice is where winter food comes from, and nobody should stand before a lake with the wrong tool. The auger takes two seconds however thick the ice is. That is its point against a pick.
- **The auger is called Ice Auger.** A made-up name would have to be explained.
- **What one points at is what one strikes.** A blow lands on the first thing in its way, and at the edge of a hole that was the ice under one's own feet. Now ice whose top can be reached is struck where the pointer is, and the floe somebody stands on only when they point at it. A hole is open sooner than one lets go of the button.
- **Ice is drawn as one sheet, not as tiles.** The game keeps whole tiles, because people walk on them. The picture asks how thick the ice ought to be (`Game::ice_looks`) and lays a smooth underside through the tiles, never more than about half a tile off. As blocks it looked like a wall with battlements, with a slit of air over the water.
- **Its looks tell what it carries.** A skin is clear and dark with a few flowers of frost on it, solid ice is white on top. Cracks run out from under the feet, further the less time is left. So nobody has to read a word to know when to step back.
- **What a fire melts and what a blow cracks both heal,** a skin in seconds and solid ice in a minute, once nobody is at work on it. Before, a lake kept every scratch for the rest of the winter.
- **Weeds and fish in the water are only pictures.** They come from the place and the time, nobody can touch them and nothing is sent. They are there so that clear ice and still water have something to show.
- **Ice keeps food.** A block in the Stores keeps 20 fresh pieces for a night and melts. It makes cutting ice worth a walk, and gives the warm lands a use for the cold ones.

### How the year looks
- **Four numbers for every painter.** Young green, turned leaves, bare boughs and snow, for each land (`src/gfx/year.rs`). The far land, the trees, the grass and the snow on the ground all take the same ones, so they never disagree. The picture comes a few seconds after the world, and nothing jumps at midnight.
- **A wood turns tree by tree.** Each tree takes its steps at a moment of its own. It looks right, and the wood is never painted anew all at once.
- **Grass turns in the shader, not in the sprites.** What is green has a mark in the atlas, and so do petals. Each art pixel turns in its own time, by the place it has in the world, so a meadow goes yellow in patches and no tile shows.
- **Snow that lies is a picture, not terrain.** Where it lies is worked out for every frame from the columns the sky reaches: on the ground, on roofs and platforms, less under trees, none under a roof, by a fire or on thin ice, which has to be seen. The shader draws it along the real edge of the ground, thicker against a step and thinner at a drop. So nothing anybody built has to change, and nothing has to be sent.
- **People sink into it halfway.** Standing on top of it they looked pasted on. A step is a mark that keeps the snow away, it costs one small rectangle, and wind and snowfall fill it in.
- **Cold decides between rain and snow.** The picture asks for the same warmth as the land does. Before, snow country always had snow and all others always rain, so in winter the woods got white in the rain.
- **The light of a season is data** (`seasons` in `sky.ron`): the winter sun stays low and pale, a summer evening takes more of the afternoon. The hours of the table stay the same, so what was tuned for one day holds for all.

## The land behind
- **Every layer glides.** A far layer moves by a small share of the camera's way, so it hardly ever moves by whole pixels. Drawn straight into the picture, it either jumps a pixel now and then or shimmers. So each layer is drawn by itself at a whole offset, where it keeps its shape, and the last pass moves it by the rest at window resolution. `every_layer_glides_by_its_own_share` holds this at home and a million tiles out, and `shot glide` writes every frame of a pan and a jump.
- **The horizon stays.** Height moves the land behind by a few pixels only, and a jump not at all: the picture waits for a jumper to come down again. Climbing to the clouds or into a pit shifts it softly towards a limit. A backdrop that goes up and down with every hop made people dizzy.
- **The picture keeps its level.** Up to two tiles higher or a good tile lower somebody may stand before the picture follows (`SLACK` in `camera.rs`). It comes after them only while they walk, so who stands and digs keeps the pointer on the same block. Without that the picture turned between up and down 26 times in 50 seconds on hilly ground, with it 9 times. Only a real fall takes the level along at once. The pointer pulls the picture by its place on the screen, not by its way from the body, or every jump would tug at it. A fall is another matter: the picture runs ahead to where it ends, and the one who falls never leaves its middle half. `a_jump_leaves_the_picture_still` and `a_fall_looks_the_same_at_any_number_of_pictures_a_second` play it in the real game at 30, 60 and 144 pictures a second.
- **Painted once, lit by the hour.** The strips hold colour and form, never light. Sun, moon, haze and mist come from a table of hours and are worked out per pixel, so one painting serves the whole day, rain and storms.
- **Nothing made by hands.** No roofs, fields or roads in the distance. A house nobody can walk to is a promise the world does not keep.
- **No two worlds have the same one.** Seed, land and stretch say what lies behind (`Place`), so a new world has another view from home, and so has every stretch of 230 tiles (`World::stretch_at`). Dice draw the whole plan and not only the place of one mountain: `every_seed_has_its_own_land` measures all pairs of 24 worlds, and a land that was only pushed aside or coloured anew would fail it. A guest sees what the host sees: `a_guest_looks_at_the_same_land_as_the_host`. The New World screen shows it before the world is made.
- **It fits the ground.** Snow lies behind snow and sand behind sand. Each of the eight lands has a painting of its own, with at least seven kinds of horizon.
- **Fire glows by itself.** Lava and embers in the ash fields have a cover one step below full. The shader takes that as a mark and gives them light of their own, so they come out at night.
- **The way through the air counts.** Haze and mist grow with the distance, so rain and fog take the mountains first and hardly touch the trees next to you (`reach` in `sky.ron`).
- **One country fades into the next.** Near a border both lands are drawn, each on its side of a soft edge that crosses the picture layer by layer. Two are on the graphics card. The next one on the way is painted ahead and waits packed, with the last few that were seen.
- **Every evening has its own colours,** mixed from gold, rose, violet and clear by seed and day (`moods` in `sky.ron`). Noon and night stay the same, so nothing jumps.
- **Birds far off belong to the day.** Seed, day and hour say where a flock is (`Backdrop::birds`), so everybody in a world sees the same one and nothing has to be sent.
- **A pit shows the sky, a hole shows earth.** Up to three tiles under the level of the ground the far land can be seen where open air leads to it (`Light::mouths`). A hole that is closed all round has the wall of the rows below behind it, and no daylight falls in.
- **Weather thins out over the ground.** Rain, fog and mist are in the air. Drawn over whole tiles at the edge of the ground, they ended in steps.

## Trees
- **Every tree is grown, none is drawn twice.** A stem that wavers, boughs that reach for the light, clumps of leaves on them, and light that is lost on its way through (`src/gfx/flora/`). The world's number, the column, the height and the land decide what comes out, so everybody sees the same tree. The kinds and which of them stand together are data (`assets/data/trees.ron`).
- **The world stays as it was.** A tree is a column of trunk tiles with leaf tiles around its top (`worldgen::crown`). The picture is grown to fit: the stem stands in its column, every leaf tile has leaves, and where one is missing the bough is bare. Where the ground falls away beside a tree, no root hangs in the air.
- **A tree that grows stays itself.** All grow up at one height first and are then drawn out to their own. Dice belong to parts (this bough, that clump), never to a running count, so a lost leaf tile changes nothing else.
- **Painted ahead, on a thread.** A picture takes a few milliseconds, so trees are painted some 26 tiles before they come into view, the nearest first. They lie on 768 rows of their own below the atlas and in the same texture, so trees stay in the one list of sprites and in its order. The farthest make room for the near ones, and one that would find no room is not painted at all. After a jump to another place the first frame waits for the trees it shows.
- **The light of the hour comes with the picture.** It holds what falls on every art pixel from the west and from the east, as the land behind does, and the shader mixes the two by the hour. The light map does the rest.
- **The wind moves whole art pixels** in the shader: the stem leans a little, boughs nod, leaves flutter each to its own beat. Bark never flickers.
- **A stump remembers its tree.** Felling writes the height into the stump's tile, so it is as thick as the tree was. In the ash, stumps nobody cut are broken trunks.

## Homes, renown and seals
- **Rooms by flood fill.** From each piece of furniture the open space around it is filled, up to 240 tiles. Closed, with a way in (door, ladder, rope or platform in its edge) and a light, it is a room. Rooms are found again only around changed tiles, every 20 ticks, so a big colony costs little. Rooms are never sent over the network: each side finds them in its own copy of the world.
- **One Stores, many doors.** The Stores are one shared pool. The first campfire and every Storeroom reach it, and Kin use the nearest. Separate stocks per room would make hauling a chore and break every recipe that reads the Stores.
- **Kin live where their bed is.** Home is a bed in a room. Kin look for work and wander around it and survey for digging around every outpost, so Kin who live deep work deep. With no home they sleep around the first campfire, or around another they are at or pass on the way there: a fire counts by its distance and half of its own distance from home. By distance alone one walked away from home every evening, to a fire somebody had left far out. You wake at your own bed, else the nearest campfire, else the first one.
- **Raids go for rooms.** A raid picks a storeroom or a bedroom near the surface on its side, else the first campfire (`Ext::raid_at`).
- **Renown is the progression.** Goals in `assets/data/renown.ron` give points. A level brings one newcomer, one more Kin in the cap and a choice of three perks. Goals, levels and perks are all data.
- **A newcomer needs a free bed in a room.** Building homes is the gate for growth. They walk in from the hill, or out of a tunnel when the bed is deep, so you see them arrive.
- **Seal keys.** A layer opens with a key made at the Forge from the riches of the layer above, set in its shrine and held against the Hush and the layer's Warden. Only the host chooses a perk online: a guest's `Cmd::Perk` is dropped on the server.

## The Kin
- **Only hands-on work may cling.** Digging, chopping, building and planting may hang on a wall. Anyone else needs ground, a platform or a ladder, falls otherwise, and drops what they were doing. Waiting spots must be firm and not at the lip of a drop.
- **Routes jump and lay platforms.** A route may hop a gap of one to three tiles or step up a one-tile ledge. Where there is no floor a route may lay platforms, each resting on rock or the one before, up to 24, from the Stores or made from wood on the spot. A Kin lays the first, then thinks again, so it lays as few as it needs.
- **Routes are checked as they go.** If the ground under the next step has gone, the Kin stops, falls and thinks again. Stuck in one tile for four seconds, it gives up the route. Failing to find a way home twice, it cuts a step through rock.
- **The job is kept.** While a Kin makes its way to a job nobody else takes it. A work spot someone stands on or walks to is not offered to anyone else.
- **Nothing left to rot.** Kin pick up what lies within ten tiles first, and fetch up to 120 tiles from home. Drops a player just dug are left to them for 40 s within 12 tiles.
- **Through rock to lit ore.** Ore one to three blocks behind a lit tunnel face is dug through to, only through stone, dirt and clay, never next to water. Ore too hard for their tools makes them ask for, and make, a better one.
- **What Kin never do** (`src/sim/manners.rs`). Always: dig under a player or the block a player is striking, open lava, dig the floor they stand on over a drop, or dig a spot planned for building. Unless a player marked it: dig what people made or put down, the floor under furniture, next to water, or into a dark cave. Never fell a tree a player planted unless asked. Each refusal leaves a short reason in the Kin panel, and every rule has a test.
- **Helping any player.** A free Kin goes to the newest block a player struck within 24 tiles and mines beside it, chops, or lights the dark. At most two per player. Free Kin within 40 tiles also fight beside a player in trouble and bring food when they are below half health.
- **Fights by the square law.** Strength is total damage per second times total health, for both sides. Kin fight at 1.5 times the foe's (1.0 if Brave, 2.5 if Timid, doubled under 30% health), kite with a bow, and otherwise run home and call up to three healthy Kin. Bosses only with a player there and three or more on our side. Numbers in `assets/data/kin.ron`.
- **Beside a player they fight at arm's length.** A Kin's blow used to count to the middle of a beast, so a Warden could only be struck from inside its jaws, and followers stood there until they fell. Now it counts to the hide, as a player's blade does. Followers step in to strike what is after their player, and step out of a Warden's jaws. In 104 fights at the fourth seal over 24 worlds the bot won 77 with it and the next change, 50 without, and less than half as many Kin fell.
- **Followers hold the shrine.** While a key turns they go to the shrine when the Hush sits on it, or when the player is more than ten tiles away or a floor lower. They used to stay at the player's side and watch it being smothered.
- **At home they hold.** During a tide or a raid Kin near the fire strike what reaches them but do not chase. In a raid, armed Kin go to a door on the raid side; the hurt and the timid go to the fire.
- **Priorities.** Food when the larder is under six days, torches before dusk, then repairs, tools, beds, lighting, preserving, better tools, stock, farm plots, saplings. Kin never spend below a keep floor, nor what a player's station order needs.
- **Nobody stands about.** With nothing asked of them, Kin gather raw things that are short near where they are and in the light, then put torches up in the dark near home.
- **A breather is planned.** Kin who always find work left no time for the scenes, jokes and requests that make them people: on a test of 18 quiet days there were 77 scenes, too few. So after 140 seconds of work, with nothing pressing, they take seven seconds off beside someone who is at ease as well. It counts as rest, not as idling, and rest has a limit of its own in `balance_of_colony`.
- **Everybody at ease is asked for a scene.** The stage looked every three seconds, asked one person and gave up if nothing fitted them. That was enough while the Kin sat about for a third of the day. A breather is over after two such looks, so with one person near a beast or on a slope the moment was gone: 81 scenes in the same 18 days once lakes and the year were in the world, 90 now that it goes on to the next person. Nor does it try scenes for more people than there are. Of 364 people asked in safety 250 had come away with nothing, nearly always because the five tries went to scenes that need a partner and none was found.
- **Silence is an answer.** A Kin who asks a player for something waits up to 50 seconds. With nobody at the keys that was 2 to 3% of the whole colony's day. Each request nobody answers makes the wait for the next one longer, up to five times.
- **Followers walk.** A follower far away walks, lays platforms or digs through, with a wider route search the farther they are, and says once if they cannot reach you. Journeys bring followers along with a small hop.
- **Thinking within a budget.** New thinks stop once a tick has used 6,000 route tiles; one think may use 12,000 (about 3 ms) before it is cut and tried again. After three cuts in a row one runs to the end. A spot no route reached is skipped for 30 s by Kin nearby. Fleeing and getting out of lava are never cut. Whoever has just finished a job thinks at once if the tick has room for it. Waiting for their turn between two jobs had cost 2% of the day. `bench_kin_thinking`: with 30 Kin, about 113,000 ticks a second and a worst tick of 5.7 ms.
- **Why they stood idle.** Watching days of traces gave causes, not one number to tune: valleys so shut in that no stone or tree was in reach, lists full of ore in sealed caves, beds claimed in another clan's hold, a stock line that wanted 300 wood before the first torch, too little fibre for beds, guards with nothing but a post, and searches refused for lack of budget remembered as "no way". Each was fixed where it arose.
- **A map of where they can walk** (`reach.rs`). The land around every home is flooded a little each tick. Lists of work are cut to it, and long ways are read off it for nothing instead of searched. The nearest few trees beyond it are kept, as reasons to lay a stair.
- **The Kin build rooms as plain marks** (`build.rs`). The player sees and clears them like their own. A site is one room at a time, with its needs made first. Houses have a door at each end so a path along the hill is never shut. The rock around a room is never quarried.
- **One colony mind in `Ext`** (`mind.rs`). At most 16 bad places kept 6 days and 16 finds kept 10 days, so nobody carries memories of their own and the state sent to guests stays small.
- **One answer to how much is wanted** (`stock.rs`). The larder, the stock list, the mines and the goals each had numbers of their own, so one gathered what the next called enough. Now everyone who gathers, cooks, sows, digs, sets out or asks for goods goes by `Game::want` and `Game::food_want`. What the days ahead ask for has one place too, `ahead`: a raid today takes twice the arrows, and a winter belongs there.
- **An expedition has an aim** (`aims.rs`). In a test of twelve days on four seeds four of six parties came home with "Nothing new this time". Now a party goes for something it can name, or not at all. The last 24 spots looked at are remembered, and seen ground is no reason to go.
- **The lost are fetched.** Whoever found no way home was moved there out of thin air after ten seconds. Now they stay put and others come with a rope of 30 tiles. Home still calls them back when nobody can go, or nobody came within three minutes.
- **Ways out of a shut valley** (`ways.rs`). On one test seed cliffs with a lip closed the land on both sides. By day four the last tree in there was down, and a third of the day went on standing about. Now somebody lays platforms until the ground beyond can be walked there and back. The search only takes steps that can be taken back, so no way ends in a drop. With this, one stock list and aims for trips, the colony is idle for about 9% of its waking day over twelve days on four seeds. When its life and its plans were first put together it was 16%.
- **A drop does not hide a way back.** The map of where they can walk took the first way it found to a tile. Beside a ladder that is a fall, and the whole gallery below counted as ground nobody returns from. A way that leads back now replaces one that does not.
- **Expeditions turn back early** (`trek.rs`). Hurt under 55%, hungry, full, late or outmatched, and they go home. Only goals with a way back are chosen. The floor is the first closed seal, or the layer their best pick is made for.
- **The better one takes the job.** Before taking a job a Kin asks if someone free is nearer or more skilled, by one score. It keeps two from chasing the same block.
- **Fear has limits.** What is behind rock is no threat until it is close, whoever just ran does not answer the next cry from the same place, and a starving Kin takes worse odds. Without these a pit with a beast at the top starved three.
- **Work is worth so long a walk and no more.** Own work takes a way at most 40 steps longer than the straight one, unless it is close to home, part of a room begun, or marked by a player. Loose things in deep caves far from home are left. Most deaths came from long lone walks through the deep for a torch or a lump of coal.
- **Rescue with sense.** As many go as it takes to beat what stands over the fallen. Out in the wild with several down, as many go as lie there, or nobody. One after another they only made it worse.
- **Three old loops in `path.rs`** starved whole groups: a leap down through a hole under its far lip, a platform laid from a corner nobody can hold on to, and a mark on a tree trunk nobody was allowed to take. Each has a test.
- **Snuffed lamps are lit again.** The Hush blew out the lamps of a room, and unlit it was no home any more. They now go on the list of repairs.
- **Mines by the day.** At most three on the first day and one more each day, only while stone, coal or ore is short, so no hill is hollowed out at once.
- **Lamps near home only.** Every path walked used to ask for torches, so torches bred more torches in far caves. Now only within 48 tiles of a home or a player's marks.
- **A guard walks rounds at night** rather than stand. Standing counts as idle in our tests.
- **Levels and ranks by formula** (`renown.rs`). Past the written levels each asks one more than the last. A perk at rank r gives `most * r / (r + most / amount - 1)`: exactly `amount` at rank 1, always rising, never reaching `most`.
- **Made goals have ids that say what they are** (`goals.rs`), such as sort and number, so a save remembers them and any version can read them.
- **Short lines.** Bubbles say what they are doing in a few words. The full reason is in the Kin panel.
- **Each Kin keeps their own pack** (`Ext::packs`). Leading a Kin hands you their tool, weapon, garb and pack; letting go leaves yours with them. When the one you steer falls, the pack goes with the Lantern.

## The life of the Kin
Before building, we looked at what players praise and dislike in colony and fishing games. Loved: people who act on each other, stories you can retell, a calm wait and then a rush. Disliked: one bad mood that topples a colony, events and lines that repeat, fishing that starts too hard or strains the hand.

- **State in `Ext::life`, never in `Kin`.** Saves of v0.1.0 open as they are (`tests/old_save.rs`, with a world made by that release). Bodies are read from id and traits, so they need no saving.
- **Nothing piles up.** Pace takes the worst of tired, sad and ill. Grudges fade within about two days. Illness does not lower spirits. This is the answer to the toppling colony.
- **Illness is a warning, not a dice roll.** Only three of six ailments can kill, only when neglected for well over a day, and the colony is told first. Any care stops it: bed, food or remedy.
- **Players do not fall ill.** A cough on your own hands is a chore, not a story. Caring for others is the player's part in it.
- **One scheduler for all small events.** It keeps quiet between scenes, at least 16 seconds even in a big village in the evening, skips what was shown lately and never plays in danger or during needed work. Requests have their own clock so a joke never eats a plea.
- **Scenes are data.** A scene is a cast, places, beats, words and an end. The client turns beats into poses, so a new scene needs no code.
- **An asker is held for a moment.** Without it a Kin could pick up a job between wanting something and setting off, and the request vanished.
- **The soul is drawn in the glow layer.** The world layer has no blending, so anything see-through there would punch holes in the picture.
- **Stones keep the gear.** What the dead carried waits at their stone, so a death costs a friend, not a pick.
- **A fish fight is one small struct with its own seed.** Server and guest play the same fish. The guest feels the line at once and the server sends the fish's changes of mind and a word twice a second. The server gives the catch.
- **People cross water, nobody stops in it.** Whoever follows, hauls or idles beside an angler stands on dry ground (`path::beside`), and someone left in the water walks out. They swim along only when the one they follow swims.
- **The rod is drawn, not a picture.** One pixel wide along a curve that turns from the hand towards whatever pulls, the same for players and Kin (`gfx/angling.rs`). A stiff picture of a rod looked like a sword and could not show how hard the fish pulls.
- **A fish shows its mood, words only at first.** Words by the fish made it a game of reading and pressing. Now each mood has signs of its own that begin 0.6 seconds before it does: how the fish holds itself, what the water does, how the line hangs, what is heard. A test lands big fish by these signs alone, a third of a second late. Words help in the first three fights, and a setting keeps them.
- **A run goes where it seems to.** A fish picks its next side when it picks its next mood, so it can turn that way first, and it swims that way until it tires. Near the bank it can only run away. It stays between the banks and above the bed.
- **Everybody's rod and line are seen.** What another player holds and has on the hook comes as the same `Line` their own screen has (`guests.rs`, `Cast`). It is sent when the float or the fish does something new, and twice a second in a fight. In between each screen plays it on by the same rules.
- **The Kin fish at the pond near home.** It begins 62 tiles out, so they look for open water up to 130 tiles from home, once a day and again when it has frozen. Their line lies on the water that is there, some four tiles out. Deep water brings bigger fish, for the player as well. Both had asked for more water than a tile can hold, so neither ever happened.
- **A hooked fish is a drawn body** (`gfx/fish.rs`): a spine that bends, filled in pixel by pixel. An enlarged icon could not coil, roll over or dive.
- **Losing a big fish costs only the fish.** No broken rods, no lost bait beyond the one used.
- **Ready for seasons.** `Game::comfort` alone says how cold or hot it is where someone stands. Scenes and ailments take conditions from data (`when`), and a line can be cast, fought and landed through a one tile hole in ice.
- **Creatures react on screen only** (`gfx/beasts.rs`): a start when they notice someone, a sniff, sleep at night. What sleeps in its hollow or stands there as a stump gives nothing away.
- **Illnesses are spaced out.** About every third day at most in a colony of five, more often in a large one. Without this a cold land gave one colony ten in twelve days. The ill rest instead of standing about, which also mends them sooner.
- **Balance tests measure, they do not roll once.** The same colony with one throw of the dice changed is idle for 36 to 43% of the day, and the fourth seal was won 28 times in 48 before any of this. So the close seals are fought 48 times, and a colony over the idle limit is judged by the mean of three histories. The bar for the seals is the same as before. The idle limit came down from 42% of the day to 22%, and to 15% over all seeds, when the Kin began to plan ahead.
- **Protocol 2.** New effects, one new command and new shared state.

## Cold and heat
- **One function for everybody.** `Game::comfort` (`src/sim/feel.rs`) takes a spot and what someone wears and does there: land, height, hour, depth, fire, walls, shade, rain, a blizzard, wet skin, clothes and hard work. Bodies, illness, scenes and the shivering on screen all ask it, for players and Kin alike.
- **The air says how far, not only how fast.** Chill and heat are two bytes in `Ext::life` that drift to what the air makes of someone and stop there. So a mild winter noon is felt and does no harm however long it lasts, and only bitter weather, ignored for many minutes, gets as far as an illness. A plain sum over time would make every day in the cold end in bed.
- **Minutes to get cold, a minute at a fire to get warm.** Going in is worth it, and work goes on after.
- **It never wounds a player.** Cold or hot, they dig up to a sixth slower and heal slowly. A sign under the day appears only while it matters, and a few words come before it slows anyone down much. Dying of the weather would make the calendar an enemy.
- **Kin take turns.** At most a third of the colony warms itself or sits in the shade at once, unless it is bad for someone. After a break nobody takes another for a while, so work does not end in winter. When nothing near would help, deep in the Emberworks say, they work on.
- **No blizzard for a berry.** Food, wood, grass and things lying about more than 12 tiles from a fire are left alone while a blizzard blows, and no trip sets out in one. Marks from a player still count.
- **Clothes are things, wearing them is not a chore.** A coat, a hat with ear flaps and a straw hat lie in the Stores or in a pack. Kin take theirs when it is time and hang them back two days after they last needed them. Players just carry them. No slot, no click, no armour to give up for a coat.
- **Two ways to make each warm thing,** from hide or stuffed with grass, because nobody hunts for a colony and a land without hide has winters too. Grass has to be cut before the snow, one of them at a time, and torches come first.
- **They sew for what the season usually brings** some days ahead. Going by the day's own warmth, a new colony spent its first days in early spring cutting grass for coats against the last cold of winter, and had a third less wood by summer. After one wet or bitter day they make do with what lies in the Stores.
- **A coat is part of the figure,** with thick sleeves, mittens and a hem that is tucked in when someone sits. It keeps each person's own colour, so friends are still told apart in a row of coats.

## Arrivals and animation
- **Each arrival has its own moment.** You drop from the sky as an ember with a flip and a hero landing. A guest does the same with a trail in their colour. A newcomer drops in a pod that cracks open. Someone cut from a Silk Cocoon bursts out. Taking the Lantern is a small hop.
- **The body never moves.** The fall is drawn, not simulated, so it cannot pass through tiles. The sim only holds controls for about 1 s, and running off cuts the stand-up short.
- **One event, one timeline.** `Fx::Arrive` carries the place, the height, the fall time and any wait, so every screen draws and sounds it on the same clock. `Game::arrive(kin_id, style)` is the one hook.
- **Animation is presentation only.** `Effects::watch` (gfx/anim.rs) reads the game once a tick and keeps its own memory per person. It never writes to the game, so saves and the network are untouched; a test checks the game runs byte for byte the same with it.
- **Blows are drawn backwards from the hit.** The impact frame comes first and is held two frames, then the recoil and the wind-up for the next blow. Each tool has its own swing, and chips come from the tile's data.
- **A hard landing never holds you.** A sit, stars and a rub of the head, but holding a direction gets up at once. Holding control would be lag.
- **Gentle on the senses.** Flashes off removes the white flash and dims sparks; shake follows its setting and fades with distance.

## Playing together
The server lives in `../Cavaria-Server` and depends on this crate by path.

- **Headless build.** A default-on `client` feature gates the window, renderer, sound and UI. The server builds with `default-features = false`.
- **One protocol, one place.** `src/net` holds the messages, framing, version and the player's side of a connection, so server and game cannot drift. postcard frames behind a 4-byte length, large server frames lz4-packed, plain TCP on 7777. `PROTOCOL` is 2 and both sides must match exactly. The greeting's protocol is read the way every version writes it (`Hello` first, `protocol` its first field), so a mismatch is told plainly with both versions named.
- **Authoritative server.** The server steps the world at 60 Hz and owns the save. Players send controls and commands. Every command passes `Game::allowed`.
- **Each player steers a Kin.** A guest gets an idle Kin near home with their own pack. The first player steers the world's own Lantern bearer, so a single-player save can be hosted as it is. Guests live in `Ext` and are folded back into the colony on load.
- **Guests reuse the player's rules by swapping.** A guest's `Player` is swapped into `Game::player` for their controls and commands, so every check applies to guests through the same code. Creatures, drops, falling trees and helpers treat guests like the first Lantern.
- **Send what changed, small.** One frame per player per step carries only changes: places in fixed point, a few bits per person or creature in sight, far ones at half rate, ground as changed tiles, and the slow part every two seconds as byte patches. About 2 KB/s per player. TCP delivers in order, so deltas need no acks.
- **Predict your own person, draw others in the past.** The client runs the same movement code (`Game::predict`) and the swing timer (`Game::predict_work`), and replays on a wrong guess. Others are drawn 100 ms behind. Blocks break only when the server says.
- **Effects go to their owner.** `Game::as_person` marks what each person did, and `net::heard_by` routes it. `net::loopback` runs a server and a guest in one process for tests.
- **Sessions, not names.** Joining gives a token; coming back with it takes the old seat at once. Heartbeats each second, 5 s of silence ends a link, a seat is kept 60 s, and the client reconnects by itself.
- **Backpressure, not kicks.** A player who falls behind is skipped for a step or two. An empty server sleeps and saves only when something changed.
- **Defence in depth.** Frames from players are capped at 64 KB and never decompressed, lengths are checked before allocating, inputs are clamped, names are checked and unique.
- **One colour per player** for name tags, the Kin panel and the landing trail.

## Interface
- **Menus.** One look: a bronze-rimmed frame, chunky buttons, inset text wells, pixel sliders. Keys and pointer share one selection. The title has Singleplayer, Multiplayer, Settings and Quit over the living title world. New World has a name and a pre-rolled seed. Worlds are made or read on a thread behind a loading screen of at least 0.9 s. Nothing blinks.
- **Panels** take their colours from `src/ui/theme.rs`: dark walnut in a bronze rim, parchment text, hearth gold for what is chosen, teal for the Kin. Stations draw their own surface. The Kin row is laid out from the right so nothing hides under the detail pane.
- **No tool advice.** Hovering or striking a block says what it is and how long it takes, never which tool to use. Players find that out themselves.
- **One way to join a server.** Join a Server: address first, then an optional name and the player's name. "Save to my server list" is on by default.
- **Version on the title,** from the build, so bug reports and joining a friend name the build.

## Music
- **There is music now, also while digging.** Before, there was none out there, only a few notes made by chance at the Hearth. The owner wants comfortable music while playing, most of all at night. So the pieces are written, and `mix_is_balanced` no longer asks for silence while digging. What it kept, music that never covers the sounds of the game, is now held by `the_score_stays_under_the_world`: every piece near -29 LUFS from its first note to its last, at least 6 dB under digging, and in its loudest moment at most 1 dB over it.
- **Long silences.** Between two pieces there are mostly two to five minutes of wind, birds and crickets, and about one minute on the title screen and before a night. That keeps a piece something to look forward to. None plays twice in a row.
- **The night comes first.** A night lasts under three minutes, so a day piece only begins when it will be over before the evening, and a quiet night gets its piece within seconds of dark, unless one from the evening is still playing. With pieces of two to three minutes about 40% of the time has music.
- **The evening comes slowly.** The birds used to stop and the crickets to start within a second of nightfall. Now the birds go to rest over the last minute of light, there is a quiet moment, and the crickets begin as the night piece does.
- **Small dangers do not end a piece.** Underground something hostile is in sight all the time. Music that ended each time would only be heard in bits. So it steps back to a third and returns after six quiet seconds. A tide, a raid, a siege or a great hunter ends it.
- **Every player hears their own.** The director lives in the client with its own dice, seeded by the clock. Nothing of it is simulated, saved or sent.
- **It counts for itself.** The length of a piece is known from its notes, so the director needs no word from the sound thread and can be tested over 60 days in a blink.
- **A band of known instruments, made by our own code.** The first try was an invented instrument with single notes, and it sounded thin and like a machine. So now a felt piano, muted strings, a guitar, a harp and a celesta play together, each built from the physics of the real one. No recordings, no crate, no sound files: a piece is 9 to 16 KB of text that anybody can read and change ([MUSIC.md](MUSIC.md)). Nobody bows alone: one cello or viola by itself sounded like a pipe, so the sections carry the tunes.
- **Worked out ahead.** The band takes about 7% of a 2.3 GHz core while it plays and 13% in its fullest second, more than a sound thread may spend, and less than 10 MB of memory with the five seconds it is ahead. It is first heard once a second and a half of sound is ready, so a piece may come a moment late, which nobody notices after minutes of silence. A fade happens on the sound thread, so it is heard at once.
- **A busy machine hears a rest.** When the worker is late the piece dies away over half a second and comes back after the five seconds are full again, so there are never short bits of music. After the third time it is let go. The worker rests as long as it works, so it leaves the core to the game.

## Performance
Measured with `cavaria shot perf` (a busy colony on day 3 with 15 Kin, a raid, a storm and a flooded pit). The bench prints checksums of the world and the sound, so a faster build is shown to play and sound the same.

- **The CPU side of a frame is small,** about 0.3 ms at any window size, since the world is drawn at art resolution. Light floods row by row in buffers kept between frames.
- **The window loop sleeps.** Frames are asked for one at a time. Out of focus the game draws 30 frames a second; hidden, it draws nothing and steps the world 10 times a second.
- **The integrated GPU is preferred.** `WGPU_POWER_PREF=high` picks the fast one.
- **The atlas keeps only the rows it uses,** and the CPU copy is freed once the GPU has it.
- **The mixer works out filters and pans once per voice,** not per sample.
- **F3 shows the frame rate** and the CPU time of a frame.
- **Release profile stays default.** Fat LTO gave no gain beyond noise, and `panic = "abort"` would turn a failed world load into a crash.

## Screenshots
README and site pictures are staged scenes, `cavaria shot show:<name>` in `src/shot/show.rs`. Each lays its own ground, rooms, ore and lamps, places the Kin with a task, and runs a few seconds so swings, sparks and weather are live. One clear focus per picture, no HUD.

## Downloads and releases
- **Two branches.** Work lands on `dev`, `main` holds what was released. CI (fmt, clippy, tests, headless build) runs on both.
- **Releases are made by Actions, never by hand.** The Release workflow takes a channel (alpha, beta, stable) and works out the version from the tags and Cargo.toml (`scripts/next-version.py`): `0.1.0-alpha.N`, `0.1.0-beta.N`, then `0.1.0`. Stable only from `main`. Cargo.toml is a floor. The workflow never commits back.
- **The tag is made last,** only when every build passed, so a failed run leaves nothing to clean up.
- **One file to run per system.** `Cavaria-windows-x64.exe` with the icon and version inside, a dmg each for Apple silicon and Intel, AppImages for x86_64 and arm64 built on Ubuntu 22.04. `SHA256SUMS` beside them. Everything the game needs is built into the binary.
- **The site finds the download.** It reads the newest releases from the GitHub API, falls back to `releases.json`, and guesses the system and Mac chip. The README buttons link to `download.html?os=...`.
- **Cache-busting.** `pages.py` adds `?v=<hash>` to every css and js link.
- **Not signed yet.** Signing needs paid certificates. The site says how to open the Mac app the first time.
- **Release notes.** `scripts/release-notes.py` groups Conventional Commit subjects since the last tag (or all of them for the first release) into New, Fixes, Faster and lighter, and Under the hood. `docs/releases/<tag>.md` holds short player-facing highlights on top. The server repo does the same.
