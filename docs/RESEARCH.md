# Research (December 2026)

Evidence quality is marked. Most public commentary on why players stay or leave is anecdotal (reviews, forums), not telemetry.

## What hooks players
| Finding | Source | What Cavaria takes from it |
|---|---|---|
| Progress is a chain: new area, new danger, new material, better gear, next boss, new area. There is always something next. | [Terraria wiki, progression](https://terraria.wiki.gg/wiki/Guide:Game_progression) | Each layer is shut by a seal; breaking it opens an area, a new danger and new ore |
| Exploration pays out in tools that make exploration better. | same | Movement and echo upgrades are found in places, not only crafted |
| Split attention creates tension: mine greedily or go home and defend. Systems should be simple alone and complex together. | [Dome Keeper interview](https://www.gamedeveloper.com/road-to-igf-2023/how-dome-keeper-focuses-on-systems-that-feed-into-one-another) | Hush Tides, and noise as a price on greed |
| A simulation must be simple enough to observe and understand, otherwise players cannot turn it into stories. Events follow a rising and falling pacing curve. | [RimWorld design](https://gamedeveloper.com/design/how-i-rimworld-i-fleshes-out-the-i-dwarf-fortress-i-formula), [story generators](https://gamedeveloper.com/design/rimworld-dwarf-fortress-and-procedurally-generated-story-telling) | Few visible kin with traits and memories; a pacing Director |
| Characters that carry over between runs are remembered and talked about. | [Wildermyth legacy](https://wildermyth.com/wiki/Story_Inputs_and_Outputs) | Kin remember what happened and talk about it |
| Impact feedback should reinforce the core verb and stay restrained. | [Juice that matters](https://molbv.github.io/blog/2025-06-24-juice-polish.html), [GameAnalytics](https://www.gameanalytics.com/blog/squeezing-more-juice-out-of-your-game-design) | Effort goes into digging first: pitch, chips, shake, hit-stop |

## What makes players quit
| Complaint | Source | Our answer |
|---|---|---|
| Backpack fills in 10 to 15 minutes; loot stops feeling special. | [Steam thread](https://steamcommunity.com/app/105600/discussions/0/3190242354895564336), [review summary](https://vaporlens.app/app/105600/terraria.md) | Stacks of 999, one shared Stores, one-key deposit, crafting draws from Stores |
| Too many crafting stations. | [Core Keeper review](https://shacknews.com/article/141134/core-keeper-review) | Five stations in total |
| Colonist AI ignores players, gets stuck, dies fleeing; cannot assign who does what. | [Craft the World user reviews](https://legacy.prod.metacritic.com/game/pc/craft-the-world/user-reviews), [GOG](https://www.gog.com/en/game/craft_the_world) | Kin climb any rock beside them and lay platforms, so dug space is nearly always reachable; each has a visible thought and a settable role |
| Late-game grind, shallow once learned. | [GameBrain summary](https://gamebrain.co/game/craft-the-world) | Renown goals and seal keys give a next step at every stage |
| No goals after the base is built. | [Vintage Story thread](https://www.vintagestory.at/forums/topic/5283-player-burnout/), [developer devlog](https://voidedpixels.itch.io/superfluous-sand/devlog/154615/the-problem-with-survival-building-games-imo) | Three suggested goals always on screen, and a real ending |
| Pure survival upkeep is a chore. | same | The player never starves; only the colony eats |

## Is the hook new?
A targeted search found sound-only cave platformers ([Echolocation](https://github.com/heyshadowsmith/echolocation)) and ambience systems, but nothing combining a sound-driven mining world with a colony that lives where it builds. Absence from one search is not proof, but it is a good sign.

## Technology check
Versions read from crates.io on 2026-12-17: bevy 0.20.1, macroquad 0.4.16, wgpu 31.0.1, winit 0.30.13, cpal 0.18.2, glam 0.34.3. APIs were verified against the downloaded crate sources because wgpu 31 is two weeks old.
