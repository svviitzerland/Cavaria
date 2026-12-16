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
