# Milestone reviews
Tested with headless renders, bots and the real window. Nobody has played by hand yet.

**M1 Vertical slice.** *Good:* light, echo rings and material colours carry the mood; about 1.3 ms per frame at 2560x1440. *Weak:* the player was hard to read in the dark; glowing veins gave away unexplored rock. *Changed:* red scarf, brighter cloak, tool held at the ready; glow hidden until light arrives.

**M2 The Kin.** *Good:* colonies survive 12 unattended days on four seeds. *Weak:* idle thoughts repeated. *Changed:* thoughts react to hunger, night, friends, feuds and recent events.

**M3 The core loop.** *Good:* the Stir and Hush Tides put a price on greed. *Changed:* seal sieges are checked by a bot in `balance_of_seals`.

**M4 The deep.** *Good:* every layer has its own light, and the colourless Hush works. *Weak:* the third Warden hovered out of reach, so blades could not win (0 of 8 bot fights); dying to a Warden crashed the game; skeletons looked like checkerboards. *Changed:* flying Wardens sink when winded, the crash is fixed, skeletons have spines and ribs. Bots now win 8, 8, 8, 6 and 6 of 8 fights.

**M5 Living colony.** *Good:* the chronicle reads like a story. *Weak:* friendships and quarrels repeated endlessly without a cause. *Changed:* they have state, reasons and reconciliation, and there are four new kinds of event.

**M6 Polish.** *Good:* a new world takes 50 ms, a save 1.3 ms and 124 KB. *Weak:* the damage tint covered the screen; the ending could not be reopened. *Changed:* the tint is lighter, a test checks the sound mix, and the pause menu leads back to the ending.

## Logic audit
Each case has a test named `audit_*` in `src/sim/tests.rs`.

| Case | Verdict before | Fix |
|---|---|---|
| Torches, saplings, plants, doors, beds when the block under them is dug | Already popped and dropped as items | None; tested |
| A chest or urn losing its floor | Popped with its loot lost | Spills its loot like a broken one |
| A bed (or station) over holes | Stood on a single post under its middle | Wide things need the middle and one side |
| Stacked doors | Opening the lower door knocked the upper one off | A door stands on a door, open or shut |
| A Kin walled into a sealed pocket | Was teleported home after a while | Digs out towards home; only when truly sealed, never as a short cut |
| Falling sand on a Kin | Left them inside the sand | Hurts a little; they climb or dig out |
| A Kin in a tile that turned solid (placed block, door shut) | Stayed inside it | Climbs to the nearest free spot, opens the door, or digs out |
| The player placing a block inside a Kin | Allowed (only you and creatures were checked) | Refused, fallen Kin included |
| A block inside a creature | Refused | None; tested |
| Lava | Only hurt a Kin who was walking; anyone standing still was immune and stayed | Hurts whoever is in it; Kin flee lava in or beside their tile; the fallen burn out fast |
| Water | Kin could stand under water forever | Kin head for air after a few seconds, and drown slowly if they cannot |
| A downed Kin | Hung in the air if the floor went; only idle Kin noticed | The fallen fall; the nearest able Kin leaves any job to help |
| Falling trees | The feller walked off under their own tree | The feller stands clear until it lands |
| Doors in paths | Kin closed doors on whoever stood in them | Never shut on anyone |
| Ladders | Climbed | None; tested |
| Walking off cliffs | Routes stepped off any ledge, without harm | Routes avoid falls over five tiles when a wall leads down; a long fall on a route hurts |
| Darkness | No effect | Dark floors near home get torches; the dark lowers spirits, the timid most |
| Items dropped in lava | Burn | None; tested |
| A broken chest | Drops its loot | None; tested |

**Idle Kin.** `balance_of_colony` (12 days, nobody hands out tools) had Kin idle 66 to 76% of waking time, nearly all on "trees need an axe". Now Kin make what they lack and gather what is short. The colony step went from about 0.008 to 0.014 ms (the 48 colony days run in 25 s instead of 14 s), mostly because busy Kin plan more routes.

**M7 Homes and renown.** *Good:* any closed, lit room with furniture becomes a home, so outposts deep underground work like the first one. Renown goals give a clear next step, and newcomers only come when a bed is free. *Weak:* seed 1 idle was 37%, mostly a guard on night watch. *Changed:* idle Kin gather what the stores lack, light the dark or pick up dropped items. Average idle is about 27% on seeds 1 to 4.

## Reviews of the next version
**Words and pictures.** All new text and the other words of the interface, the README and the site, screens, lands, caverns, motion, sound and music. *Good:* nothing in the pictures was muddy, flat or flickering, and no sound clicked or clipped. *Weak:* goals and the Almanac named wrong amounts, words spoken out of sight stuck to the edge of the screen, the seal keys and Resin shared one picture, many nights away from home had no music, an open door could be torn in two, and going down with others left standing said you would wake at home. *Changed:* all of these are put right, and most have a test.

**Saves and building.** *Weak:* a save written by a later build with a new choice in a list lost all of the colony's extras, and building could put a block where someone who plays was standing. *Changed:* such a save is refused and stays as it is, and nobody who plays is built into a wall.

