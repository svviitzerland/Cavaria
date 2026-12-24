# Cavaria: game design

> **The mountain is listening. Make a home in it.**

## Directions considered
1. **The Sleeping Giant.** The world is a body you dig into. Strong image, but the idea is mostly backdrop: you would still play an ordinary mining game.
2. **The Last Lantern.** Light is the resource that holds back the dark. Beautiful and clear, but well-trodden ground.
3. **The Listening Mountain (chosen).** Sound is physical. It reveals, attracts and breaks things. It touches digging, combat and the colony at once, is easy to explain in one sentence, and produces clips (rings of light through the dark).

## Hooks
**1. The mountain listens.** Every strike rings. A *Call* sends a ring of light that makes ore ring back through rock. Noise travels: it wakes creatures, brings down loose ceilings, and raises the **Stir** of the deep.

**2. A home anywhere.** There is no fixed base. Any space you close in with walls, floor and roof, a way in and a light becomes a **room**, on the hill or a hundred fathoms down. Its furniture names it and its quality shows. The Kin live where their beds are, and Kin who live deep work deep.

**3. Renown, not levels.** Goals bring **renown**. Each level brings a newcomer walking in, if a bed is free in a room, room for one more Kin, and a choice of three **perks**. No two colonies grow alike.

## Fantasy, setting, tone
The Kin, a small folk, sealed the mountain Cavaria in to let it sleep. The keepers died, the shrines went dark, and the **Hush** rose: a silence that eats colour. Make a camp, then homes, go down, and break the five seals with keys made from each layer's riches. Warm, wry, a little melancholy, and frightening at depth.

## Loops
- **Seconds:** strike, ring, break, pick up. An unbroken run builds *Flow*: faster digging.
- **Minutes:** call to see ore, choose a route, watch the Stir, decide whether to go further.
- **A day (about 10 min):** expedition by day; at dusk the Kin go home, eat at the nearest storeroom and sleep in their own rooms. Every few nights a **Hush Tide** attacks.
- **A session:** reach a goal or two, earn a level of renown, choose a perk, make room for the newcomer. Make a seal key, hold its shrine, open a layer.
- **A world:** open the five seals, then go down through the Below, one stratum after another. Nothing ends a world.

## Systems
### World
Endless up, down and sideways, made region by region from a seed. Only 1,048,000 tiles out, a walk of a day and a half, does it end in a wall of stillstone. The surface has eight countries: green woods, snow, red woods and dunes from close to home, and heath, fens, high peaks and ash fields further out. Under it lie five layers: Rootways or Stonewood, then one each of Chime Caves, Glowmoss Gardens or the Weft, of Drowned Halls, Frost Hollows or Salt Halls, and of Emberdeep, Amber Ossuary or Rust Fens, then the Hush. A layer's biome changes with distance from home. Layers are 260 to 400 tiles thick, thicker as they go down. They are separated by unbreakable stillstone with a seal shrine above it. Each world also has an **Omen** that bends a rule, and generated names for itself and its places. Falling sand, flowing water and lava (which make obsidian), loose rubble that noise brings down, plants and crops that grow.

### The Below (`assets/data/strata.ron`)
Under the last seal the ground never ends. It is cut into strata about 210 tiles thick, each worked out from the seed and its number alone:
- a **biome**, a guest biome whose creatures have moved in, a hue and a name of its own;
- one or two **twists** out of twelve that change how it plays: dim, brittle, flooded, vents, rich, echoing, webbed, still, heavy, weightless, wild, hollow. No biome or twist comes back within four strata;
- every fourth stratum ends at a **gate**. Its key is made from what the strata above hold, and its **Warden** has two traits drawn from ten.

Danger rises in a straight line: at stratum n creatures have 1 + 0.10n times the health and 1 + 0.06n times the harm, rock is 1 + 0.08n times as hard, and finds are 1 + 0.125n times as rich. **Tempering** keeps pace: Harkstone, found only here, takes a kind of tool, weapon or garb up by a tenth per step, for ever, at 4 + t Harkstone for the next step from +t. Each opened gate or seal makes everyone a little tougher. The deepest point reached shows in the Colony panel and on the map.

### Far lands
Home is gentle. Every 800 tiles further out, creatures get 12% more health and 6% more harm, and finds grow by 6%. High up there are peaks that rise past the old sky, and floating stones with cloudstone and Skybloom to build up to.

### The year (`assets/data/seasons.ron`)
Four seasons of six days, sliding into each other. A world begins on a green morning in spring, with the last thin snow in the shade. Each land takes them in its own way: the green woods have a real summer and a real winter, snow country barely thaws, the dunes burn by day and freeze on a winter night, the ash never freezes. Days are longer in summer. One day in six is out of character: a cold snap, a mild spell, a heat wave. Rain, storms, fog and wind have their months, and a storm in the cold is a blizzard. A few rows under the ground it is always mild.

Under the open sky plants rush in summer and rest in winter. A cellar or a lit room grows all year. Berries come twice as fast in summer, flowers in spring, mushrooms and dead wood in autumn, and fresh food keeps in the frost.

The Kin get ready for winter by themselves. From the end of summer they want more food, wood, coal and torches in the Stores, a day of food more for every day ahead on which nothing grows. In the last two days of autumn everything ripe outside comes in, however full the larder is. Whoever has no coat gets one, and holes in the roofs people sleep under are closed. Nobody sows in frozen ground, the seed keeps until spring. Three days and one day before winter the player hears how the colony stands: days of food, and who has no coat yet. The Colony panel says the same from six days before until spring. The chronicle keeps how each winter began and who came through it.

Creatures follow the year too. Hares are everywhere in spring, scuttlers in summer, and in autumn there are twice as many rootboars in the woods, with meat to win and tusks to mind. In winter reedbacks sleep and frost wolves come out of the snowfields into the woods, the heath and the peaks at night. Each season has one thing to look forward to and one to look out for: the Almanac has them on its page of the year, and the season with the warmth of the air stands under the day.

### Fishing (`assets/data/fish.ron`)
Cast a rod into open water and click when the float dips. Small fish come straight in. A big one fights: hold to reel, ease off before the line breaks, and watch the fish. Small fish always turn up, in any open water, still or running. The big ones live in the water they are in: one or a few to a pond, with a size of their own. You can see their shadows, and they are what one fishes for. Deeper water brings bigger fish.

- **On the bank** (`sim/fishing.rs`): big fish fight with moods drawn from temper and seed. Tension, arms and the fish's strength are the whole game. The right answer to what it does tires it, a wrong lean can cost the line, and a tired fish left in peace gets its breath back. The fish, the water, the line, the rod and the sound show each mood a moment before it comes (`gfx/signs.rs`). Words say it only in a player's first three fights, or always with a setting. What then becomes of the fish and its catcher is chosen by the fight (`sim/landing.rs`): into the arms, a slap with the tail, out of wet hands, on the head, over them, or both of them on the ground. A heavy one knocks anybody over.
- **Fishing through the ice** (`sim/icefish.rs`): the line goes through a hole and nowhere else. A cast on closed ice slides and lies there. Three fish live below: the Tinsel Smelt near the bank by day and in schools, the Night Burbot over deep water in the dark, and the Rime Pike far out at dawn and dusk. Bites are slower and quieter: the float trembles, lies too still, or goes down. The rim of the hole wears a tight line. A big fish needs a hole two tiles wide and a giant three, so somebody has to widen it while the fish pulls: the angler with the right mouse button, or a friend. The hole freezes over while one waits, and a click breaks it open.

### Water and ice
Every new world has a pond near home and a lake within a walk, and further out rivers, warm springs, the shallow pools of the fens and a sea. In the cold, water freezes from the banks and from the top down: a skin first, then one to three tiles, always with water left below. Rivers freeze late, a sea hardly ever, a warm spring never. In spring the ice goes grey and thin, breaks into floes and is gone. Young ice is clear and dark: one sees the weeds and the fish under it. White ice is old and thick.

Solid ice carries anyone and is slippery. Thin ice creaks, cracks and gives way under whoever stands still on it: first a crack runs out from under the feet, and there is a second to step back. Anything at all makes a hole, each thing at its own pace, and an **Ice Auger** drills a clean one in two seconds. A fire on the ice melts a bowl into it and falls through its own hole. A hole skins over and shuts again unless a fire or a fighting fish keeps it open. Whoever plays is also told in words when it cracks under them.

### Places with something to do
Fallen houses to climb down through, old works with full carts and a lift to mend, buried bridges with a watch house, vaults that open to a Call or to torches, a giant asleep on its hoard, and watchtowers that put the land on your map.

### Sound
A noise has a position and loudness, travels through open space and is muffled by rock. Creatures hear it, rubble falls from it, and it adds to Stir, scaled by depth. High Stir draws attackers and finally the **Listener**: blind, unkillable by normal means, hunting only sound. Stand still and it passes.

### Rooms (`assets/data/rooms.ron`)
A flood fill from each piece of furniture finds the open space around it. It is a room when the fill is closed (walls, floor, roof, at most 240 tiles), has a way in (door, ladder, rope or platform in its edge) and a light. Rooms are cached and found again only where the ground changed.
- **Kind** from what is inside: Bedroom (bed), Kitchen, Workshop (Workbench, Forge or Loom), Storeroom (Store Chest or barrel), Hall (table).
- **Quality** from 0 to 3 stars: size, two or more lights, and decoration. Water on the floor spoils it.
- **Bonuses** that grow with quality: Kin rest faster in their own Bedroom, meals from a Kitchen room come out bigger, Kin make things faster in a Workshop, a Hall lifts everyone's spirits, and a Storeroom is a door to the Stores.
- **One Stores.** The Stores stay one shared pool. The first campfire and every Storeroom are doors to it. Kin put things away and eat at the nearest one, so an outpost deep down saves the long walk.
- Press **B** to see every room outlined with its kind, or hover a room.

### Homes and camps
The first fire is a **campfire**, a temporary camp. Before any home exists the Kin sleep around it. More campfires can be made anywhere. Each Kin claims a bed in a room as their **home**. Far from it they sleep in any free bed that stands about. E on a bed makes it yours. They go home to rest, mend and sleep, and look for work around it. Respawn is at your own bed, else the nearest campfire, else the first one. Raids go for a storeroom or a home near the surface.

### Renown and perks (`assets/data/renown.ron`)
Goals, three shown at a time, each worth some renown. After the written ones come made ones, scaled to the colony: goods to deliver, depth reached, land seen, rooms, beasts, rescues, clans, homes deep down or far away. They never run out, and neither do levels. The first fourteen are written, and each one after asks one more than the one before. Each level:
- a **newcomer** walks in from the hill or out of a tunnel near the free bed, but only if a bed in a room is free;
- the **Kin cap** rises by one up to `kin_most`, and past that a level brings goods instead;
- the host picks one of three **perks** (dig faster, hit harder, thick skins, menders, green hands, lamplighters, lucky finds, long strides, thrifty builders, soft steps, good cooks, quick makers, and nine more such as hauling more, longer expeditions, old maps, saplings where trees fell). A perk can be taken again in **ranks**, each giving a little less than the last.

The HUD shows the renown bar and the next three goals. The Colony panel (**T**) shows level, perks, goals and rooms.

### Seals
Each layer's seal opens with a key made at the Forge from that layer's riches: Root Key, Vein Key, Deep Key, Ember Key, Heart Key. Set it in the shrine and hold the shrine while the Hush and the layer's Warden come. Kin who walk with you clear the Hush off the shrine, and strike the Warden at arm's length. Then the seal breaks across the world. The last one opens the Below.

### The Kin
They have a name, look, two traits, skills that grow, hunger, rest, spirits, friendships and memories. They dig marks, build plans, farm, cook, fight and follow you. They always show what they are thinking, and the Kin panel says why. Fear, grief and grudges come from remembered events. Nobody stands about: with nothing asked of them they gather what is short near where they are, in the light, and put torches up in the dark.

### What the Kin do for themselves (`src/sim/{stock,build,ways,aims,trek,watch,mind,reach}.rs`)
- **Stocks.** One list in `kin.ron` says how much of each thing the colony wants, and everybody asks it. Twice the people want half as much again. An ore counts once there is a pick for it, arrows once somebody shoots, and twice as many on the day of a raid. Food is counted in days.
- **Homes.** Short of beds, they pick a spot near home and raise a small house with a door at each end, or dig a room into the rock. Later a storeroom and a hall. The Workbench, Forge, Kitchen and Loom are for the player to make: the Kin find them wherever they stand and work there. The plans are ordinary marks: clear one and the whole plan ends, and they leave that spot alone for some days.
- **Mines.** A sloping tunnel close to home when no stone is within reach.
- **Ways.** Where a cliff ends their land within 120 tiles of home they lay a path of platforms over it, at most one begun a day.
- **Expeditions.** Two or three go out on a quiet morning with food and torches, and never without an aim: ore the Stores are short of, a place somebody found, or ground nobody has seen, down below or over the hills. Without six torches they only go over the hills. They come home with something or with news.
- **The lost.** Whoever finds no way home sits down with the light on. Two or more go after them with a rope at any hour that leaves time before dark, and pull them up hand over hand. When nobody can, home calls them back.
- **Free hands.** With nothing to do they talk, sit down, or practice with their weapon, up to a Fighting skill of 3.
- **One shared mind.** Where things went badly and what was found is known to all, and fades in days.
- **The day ahead.** Before a raid or a tide those far away come in and the hurt lie down. Guards walk rounds between homes at night.
- **What stays with the player.** New layers, seals, the design of the base. Building and expeditions can be switched off in the Colony panel.

### The life of the Kin
Everything here is decided by the sim and seen by every player.
- **Bodies** (`sim/life.rs`): strength, stamina and constitution from who they are, trained by use. They touch harm, digging, load, pace, tiring and illness.
- **Tired**, five stages from rest. The worst of tired, sad and ill counts for pace, never all three.
- **Cold and heat** (`sim/feel.rs`): everybody, player or Kin, has a chill and a heat from 0 to 100. From 15 it shows, from 35 work is slower and rest runs out faster. A Kin left above 60 in the cold for long falls ill. Heat only tires. Rain and a swim cool people in warm air and chill them in cold air. A fire, a room, shade, water, work and clothes help. Kin see to themselves, a third at a time.
- **Clothes for the weather**: a warm coat and a warm hat (hide, or more grass), a straw hat (grass), made at a Workbench. The colony makes them when the season nears, takes them from the Stores and puts them back after.
- **Illness** (`sim/ails.rs`, `ails.ron`): six ailments with a cause, a course, a bearing that tells which it is from afar (`gfx/ailing.rs`), and care: a warm bed, a remedy, someone at the bedside.
- **Feelings** (`sim/social.rs`, `social.ron`): grudges grow from remembered events, cool by themselves, and end in making up. Players can step in with E.
- **The stage** (`sim/stage.rs`, `scenes.ron`): antics, kindness, squabbles and mourning as short scripts of beats. One scheduler decides when, by quiet, danger and what was shown lately. A scene about a thing (a fire, a stump, a flower, a creature, a puddle) is played beside it or not at all. Kin at work take a breather after a good stint, and that is when most of the day's scenes begin.
- **Requests** (`sim/asks.rs`, `asks.ron`): one at a time. E agrees, X says not now, walking off is an answer too.
- **Passing** (`sim/passing.rs`, `passing.ron`): they lie on their back, their lantern beside them. A white soul with their face and hat rises, goes to a friend and comes apart into what that land is made of. What grows there belongs to that land. The lantern goes out last, and a stone by the Hearth can be read.

### Machines and blasting (`src/sim/works.rs`)
- **Signals.** A Lever, a Pressure Plate, a Sound Sensor that hears a noise or a Day Sensor by day gives a signal. Wire carries it, an Inverter turns it round. It opens doors, lights Signal Lamps, runs Drills, stops Belts and lights TNT.
- **Things move by themselves.** A Drill bores up to ten blocks ahead and puts what it digs out behind it. Belts carry it along or up, Springs throw it, Portals send it far away, and a Hopper drops it in the Stores.
- **TNT** is lit by Fuse, by hand or by a signal. It breaks everything within five blocks and lights the next one. The Kin run.
- **Portals** come in pairs of one tone. Step through one and come out of the other, company and all.
- **The Mixing Table** makes one thing of two (`assets/data/combos.ron`). What does not fit comes off again. A Belt can feed it.

### Player
Runs, jumps, clings to and climbs walls, ropes down, calls, digs, builds, fights. No hunger; meals are buffs. Holding **H** takes you home (your bed, or the campfire) after a short wait, so there is no long walk back. From home you can travel to Waystones, open seals and outposts. On death you wake at home and your loose materials wait where you fell.

### One people: the Lantern
The one you steer is a Kin like the rest, and you can steer any of them.
- **One body.** Everyone, the person you steer included, is 0.6 x 0.95 tiles and fits a one-tile tunnel.
- **One look.** Everyone is drawn with the Kin rig. The one you steer carries the **Lantern**, a small warm lantern on the pack and a soft halo, so they are easy to find in a crowd.
- **The Lantern passes.** Tab steers the next person and Shift+Tab the previous one, or click "Take the Lantern" in the Kin panel, or hold Alt and click a Kin. Leading a Kin hands you their tools and pack.
- **Needs still count.** The one you steer still gets hungry and tired, at half speed.
- **Death.** If the Lantern-bearer falls, the Lantern goes to the nearest living Kin. With nobody left there is a quiet moment, then a wanderer finds the fire and takes up the Lantern. Land, homes, Stores, seals and renown stay. The people and what they had learned are gone. Two days of peace follow.

### Together
A shared world runs on a dedicated server. Everyone who joins carries a Lantern of their own. The colony, its Stores, rooms, renown, raids and seals are shared, and the server decides them. Only the host chooses perks. See docs/DECISIONS.md and the Cavaria-Server README.

### Talk and commands (`assets/data/commands.ron`)
One line for both. Words are for everybody, a line that begins with a slash is a command: `/word what how-many who`.
- **Names are typed as people see them,** in any case, and the beginning is enough while only one thing fits: `/give cop pick`. How many may be left out and is then 1, who may be left out and is then you.
- **Everybody:** `/help`, `/who`, `/tell`, `/where`, `/mute`, and what the panels can do: `/rally`, `/come`, `/job`, `/make`.
- **Whoever keeps the world:** `/give`, `/time`, `/season`, `/weather`, `/go`, `/heal`, `/kin`, `/spawn`, `/calm`, `/kick`. Alone that is you. On a server it is whom the owner named.
- **Each does one thing and hurts nobody.** One lands on firm ground, time only moves on, and no command opens a seal or goes past a closed one.
- **Limits:** 120 letters a line, 999 of a thing, 99 made, 20 creatures, 10 Kin, 9999 fathoms. Six lines at once on a server, then one every 1.2 seconds.
- **The Kin hear what is said close by** (14 fathoms): up to five look up, one or two answer to a hello, a good night, thanks, praise, a goodbye, a sorry, food, a dance, a laugh and "how are you". Whoever is called by name answers alone and comes closer. Not at work, asleep or in danger. "Help" with something hostile near calls whoever can fight.
- **The answer is one short line** for whoever typed it. A mistake names the nearest right word and changes nothing.

### Director
Tracks tension (recent damage, deaths, Stir) and time since the last beat, then picks an event whose conditions fit: travellers, quakes, infestations, gifts, quarrels, feasts. It avoids piling onto a struggling colony.

## Not doing (and why)
Gamepad in 1.0, durability (a chore), player hunger (a chore), separate inventories per storeroom (hauling between them would be a chore).
