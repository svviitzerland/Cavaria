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
- **A world:** break the last seal and the mountain wakes.

## Systems
### World
Endless, made region by region from a seed. Surface (one of 3 climates), Rootways, three middle layers drawn from six biomes (Chime Caves, Glowmoss Gardens, Drowned Halls, Frost Hollows, Emberdeep, Amber Ossuary), then the Hush. Layers are separated by unbreakable stillstone with a seal shrine above it. Each world also has an **Omen** that bends a rule, and generated names for itself and its places. Falling sand, flowing water and lava (which make obsidian), loose rubble that noise brings down, plants and crops that grow.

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
The first fire is a **campfire**, a temporary camp. Before any home exists the Kin sleep around it. More campfires can be made anywhere. Each Kin claims a bed in a room as their **home**: they go there to rest, mend and sleep, and look for work around it. Respawn is at your own bed, else the nearest campfire, else the first one. Raids go for a storeroom or a home near the surface.

### Renown and perks (`assets/data/renown.ron`)
Goals, three shown at a time, each worth some renown. Levels at set totals. Each level:
- a **newcomer** walks in from the hill or out of a tunnel near the free bed, but only if a bed in a room is free;
- the **Kin cap** rises by one;
- the host picks one of three **perks** (dig faster, hit harder, thick skins, menders, green hands, lamplighters, lucky finds, long strides, thrifty builders, soft steps, good cooks, quick makers).

The HUD shows the renown bar and the next three goals. The Colony panel (**T**) shows level, perks, goals and rooms.

### Seals
Each layer's seal opens with a key made at the Forge from that layer's riches: Root Key, Vein Key, Deep Key, Ember Key, Heart Key. Set it in the shrine and hold the shrine while the Hush and the layer's Warden come. Then the seal breaks across the world. The last one ends the world.

### The Kin
They have a name, look, two traits, skills that grow, hunger, rest, spirits, friendships and memories. They dig marks, build plans, farm, cook, fight and follow you. They always show what they are thinking. Fear, grief and grudges come from remembered events. Nobody stands about: with nothing asked of them they gather what is short near where they are, in the light, and put torches up in the dark.

### The life of the Kin
Everything here is decided by the sim and seen by every player.
- **Bodies** (`sim/life.rs`): strength, stamina and constitution from who they are, trained by use. They touch harm, digging, load, pace, tiring and illness.
- **Tired**, five stages from rest. The worst of tired, sad and ill counts for pace, never all three.
- **Illness** (`sim/ails.rs`, `ails.ron`): six ailments with a cause, a course, signs worn on the body, and care: a warm bed, a remedy, someone at the bedside.
- **Feelings** (`sim/social.rs`, `social.ron`): grudges grow from remembered events, cool by themselves, and end in making up. Players can step in with E.
- **The stage** (`sim/stage.rs`, `scenes.ron`): antics, kindness, squabbles and mourning as short scripts of beats. One scheduler decides when, by quiet, danger and what was shown lately.
- **Requests** (`sim/asks.rs`, `asks.ron`): one at a time. E agrees, X says not now, walking off is an answer too.
- **Passing** (`sim/passing.rs`): the body rests, a white soul rises and sinks into the land, something grows, a stone stays to be read.
- **Fishing** (`sim/fishing.rs`, `fish.ron`): big fish fight with moods drawn from temper and seed. Tension, arms and the fish's strength are the whole game.

### Player
Runs, jumps, clings to and climbs walls, ropes down, calls, digs, builds, fights. No hunger; meals are buffs. Holding **H** takes you home (your bed, or the campfire) after a short wait, so there is no long walk back. From home you can travel to Waystones, open seals and outposts. On death you wake at home and your loose materials wait where you fell.

### One people: the Lantern
The one you steer is a Kin like the rest, and you can steer any of them.
- **One body.** Everyone, the person you steer included, is 0.6 x 0.95 tiles and fits a one-tile tunnel.
- **One look.** Everyone is drawn with the Kin rig. The one you steer carries the **Lantern**, a small warm lantern on the pack and a soft halo, so they are easy to find in a crowd.
- **The Lantern passes.** Tab steers the next person and Shift+Tab the previous one, or click "Take the Lantern" in the Kin panel, or hold Alt and click a Kin. Leading a Kin hands you their tools and pack.
- **Needs still count.** The one you steer still gets hungry and tired, at half speed.
- **Death.** If the Lantern-bearer falls, the Lantern goes to the nearest living Kin. With nobody left, the mountain falls silent and the world ends.

### Together
A shared world runs on a dedicated server. Everyone who joins carries a Lantern of their own. The colony, its Stores, rooms, renown, raids and seals are shared, and the server decides them. Only the host chooses perks. See docs/DECISIONS.md and the Cavaria-Server README.

### Director
Tracks tension (recent damage, deaths, Stir) and time since the last beat, then picks an event whose conditions fit: travellers, quakes, infestations, gifts, quarrels, feasts. It avoids piling onto a struggling colony.

## Not doing (and why)
Gamepad in 1.0, durability (a chore), player hunger (a chore), separate inventories per storeroom (hauling between them would be a chore).
