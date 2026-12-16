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
