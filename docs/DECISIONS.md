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
