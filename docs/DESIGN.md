# Cavaria: game design

> **The mountain is listening. Give it something worth hearing.**

## Directions considered
1. **The Sleeping Giant.** The world is a body you dig into. Strong image, but the idea is mostly backdrop: you would still play an ordinary mining game.
2. **The Last Lantern.** Light is the resource that holds back the dark. Beautiful and clear, but well-trodden ground.
3. **The Listening Mountain (chosen).** Sound is physical. It reveals, attracts and breaks things; and the colony's songs, written from real events, are how you progress. It touches digging, combat, colony and music at once, it is easy to explain in one sentence, and it produces clips (rings of light through the dark) and stories (the songs).

## Hooks
**1. The mountain listens.** Every strike rings. Digging plays a rising melody, and a *Call* sends a ring of light that makes ore sing back through rock. But noise travels: it wakes creatures, brings down loose ceilings, and raises the **Stir** of the deep.

**2. Your stories are your tech tree.** Things that really happen become **Deeds**: a depth record, a rescue, a death, a foolish accident. At the Hearth you weave up to three Deeds into a **Song** with real lyrics and a generated melody. Songs give lasting powers, and only a song can ring the ancient bells that open the next layer. A disaster is never only a loss: it is a verse.

## Fantasy, setting, tone
You are the **Cantor** of the Kin, a small folk whose songs kept the mountain Cavaria asleep. The songs were forgotten, the bells stopped, and the **Hush** rose: a silence that eats colour. Gather the Kin, go down, ring the five bells. Warm, wry, a little melancholy, and frightening at depth.

## Loops
- **Seconds:** strike, ring, break, pick up. An unbroken run builds *Flow*: higher notes, faster digging.
- **Minutes:** call to see ore, choose a route, watch the Stir, decide whether to go further.
- **A day (about 10 min):** expedition by day; at dusk return, deposit, craft, weave a song. Every few nights a **Hush Tide** attacks.
- **A session:** reach a bell, perform a song of the right theme, hold the shrine while it tolls, enter a new layer.
- **A world:** ring the Heartbell with your whole saga. Carry one song into the next world.

## Systems
### World
400 x 640 tiles, deterministic from a seed. Surface (one of 3 climates), Rootways, three middle layers drawn from six biomes (Chime Caves, Glowmoss Gardens, Drowned Choir, Frost Hollows, Emberdeep, Amber Ossuary), then the Hush. Layers are separated by unbreakable stillstone with a bell shrine above it. Each world also has an **Omen** that bends a rule, and generated names for itself and its places. Falling sand, flowing water and lava (which make obsidian), loose rubble that noise brings down, plants and crops that grow.

### Sound
A noise has a position and loudness, travels through open space and is muffled by rock. Creatures hear it, rubble falls from it, and it adds to Stir, scaled by depth. High Stir draws attackers and finally the **Listener**: blind, unkillable by normal means, hunting only sound. Stand still and it passes.

### Deeds and Songs
Six themes: **Delving** (dig speed), **Valor** (damage), **Sorrow** (health and Hush resistance), **Hearth** (recovery, kin spirits), **Wonder** (light, call range), **Mischief** (movement, luck). Deeds have a theme, weight, people, place and day. Up to three weave into a song. Power is the sum of weights, with bonuses for *Kindred* (one theme), *Arc* (sorrow answered by another theme) and *Hero* (the same person in all). Three songs are active at once, more as bells ring.

### Bells
Each bell asks for a theme (two choices) and a minimum power. Performing starts a siege: the lyrics are sung while the bell tolls and the Hush and the layer's Warden come for it. Success shatters the seal across the world, brings a new kin, and grants a permanent gift.

### The Kin
They have a name, look, two traits, skills that grow, hunger, rest, spirits, friendships and memories. They dig marks, build plans, farm, cook, fight, sing and follow the Cantor. They always show what they are thinking. Fear, grief and grudges come from remembered events.

### Player
Runs, jumps, clings to and climbs walls, ropes down, calls, digs, builds, fights. No hunger; meals are buffs. *Homeward Hymn* returns you to the Hearth after a short channel, so there is no long walk back. On death you wake at the Hearth and your loose materials wait where you fell.

### Director
Tracks tension (recent damage, deaths, Stir) and time since the last beat, then picks an event whose conditions fit: wanderers, quakes, infestations, gifts, quarrels, feasts. It avoids piling onto a struggling colony.

### Goals
A data-driven goal list shows up to three next steps from the first second to the last bell.

## Not doing (and why)
Multiplayer (would dominate the engineering), gamepad in 1.0, durability (a chore), player hunger (a chore).
