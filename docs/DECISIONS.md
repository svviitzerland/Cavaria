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
| 22 | Alerts are a few words with an icon; the HUD, not the simulation, decides their kind | Players said the old cards felt like a website. The sim keeps saying title, body and colour, so 70 call sites stay untouched; a tested classifier in hud.rs picks danger, discovery, colony or info, and the full text waits behind a hover |
| 23 | One right column: an icon rail at the screen edge, one goal at a time | "Everything on the right is untidy." Forecasts show only when a day or less away; the goal's how-to opens on hover instead of always printing three lines |
| 24 | Teach with contextual key prompts, not text | Like action games: a key cap and two to four words over the thing, gone once done, never again once learned. Data in hints.ron; learned ids in Ext; learned when done in the right situation or after being shown, so players who already know never see it |
| 25 | Hands and stations craft in different places: a pouch in the pack, and a view of its own per station | Players found one recipe list with different contents confusing; a station should feel like that station, and the few hand recipes should be one click away and point at the Workbench |
| 26 | Station makes take a short moment (0.9 s) in the view; hand makes are instant | The blow, sparks and sound make a make feel earned without slowing anything; nothing is spent until the moment ends, so leaving costs nothing |
| 27 | Kin fill station orders from the Stores through the Cook job | Reuses the cooking task and priorities instead of a new job column; orders sit in `Ext.work`, so saves keep their layout |

## 0.2 balance
Checked by `balance_of_progress`, a bot that plays from bare hands to a Chimesilver Pick through real inputs (three seeds; raids and Hush Tides off).

| Step | Before | After | Asserted |
|---|---|---|---|
| Workbench | 0.3–0.4 min | 1.0–2.7 min | 0.75–4 |
| Flint tools | 2.2–2.7 min | 5.4–8.3 min | 4–10 |
| Forge | 5.7–7.4 min | 10.4–12.6 min | |
| Copper pick | 9.3–11.9 min | 13.6–20.5 min | 11–24 |
| First silver | 16.8–22.7 min | 20–25.6 min | |
| Silver pick | n/a | 27–39 min | 24–55 |

- **Tools:** each tier is ×1.7 faster: wood 0.55, flint 1.0, copper 1.7, silver 2.9, steel 4.9, ember 8, heart 13. Bare hands: 0.18 on wood and 0.3 on earth (about five times slower than flint), and nothing on stone.
- **Hardness:** each layer's stone takes about 1 s with that layer's pick (stone 1.5, chimestone 3.6, choirstone 5.5, emberrock 8.5, hushstone 14). The first ore of a tier takes about 3 s with the least pick that can cut it (copper 3.0, silver 6.5, deepsteel 9.5, emberglass 16, heartsong 26). A trunk takes 4.0 s with power 1, so about 22 s by hand.
- **Costs:** Workbench 12 planks + 4 wood. Flint pick 14 stone, 4 wood, 4 fibre. Forge 40 stone, 14 clay, 6 coal. A silver bar is 4 ore. From silver up, tools need the bars of the tier below and something from another layer (quartz, chitin, obsidian, hushsilk).
- **Scarcity:** a tree gives two logs in three. Metal ore never lies within 24 tiles of the grass. Surface copper ×0.4, Rootways copper 2.6→1.6, silver 2.0→1.4. The home copper seam is 28+ deep. Torches cost resin (from felled trees) or coal. Fresh food loses a sixth each dawn. Chests give half as much, and a charm half as often. The start kit is smaller.
- **Kin:** fell trees only with an axe of their own or one in the Stores. With nothing to do they fetch and forage instead of idling. Farming continues until the larder holds 12 days.
- **Raids:** Dimmers are thieves. When a raid ends, Kin they knocked down near the Hearth get back up, so an undefended colony loses Stores, not everyone.

## Menus before play (0.3)
- **No blinking:** the seed box was focused on open and its hint alternated with the caret at 2 Hz, which read as a flashing "chance" label. Boxes now open unfocused, hints never blink, and the caret blinks once a second and holds still while typing. A client test asserts the screen is unchanged frame to frame until a box has focus.
- **One look:** a bronze-rimmed frame, chunky buttons lit amber when selected, inset text wells, pixel sliders and switches. Keys and pointer share one selection; hovering only takes it when the pointer moves.
- **Title:** Singleplayer, Multiplayer, Settings, Quit over the living title world, darkened top and bottom. No Continue: Singleplayer is one step from every world.
- **New World:** a name (defaults to the seed's own name) and a seed (pre-rolled, dice to reroll). The preview reads only what the generator decides before any region exists (name, climate, omen, ground heights): under a millisecond. No other options, as `Game::new` takes only a seed.
- **Loading:** worlds are made or read on a thread; the bar eases towards an estimate, fills when the world arrives, and the screen fades through black into play. At least 0.9 s so it reads as a moment rather than a flicker.
- **Logo:** one idea, the word cut out of the mountain: lantern-lit stone letters, carved deep, grass on their open tops. Painted pixel by pixel in `gfx/logo.rs`, drawn at whole-number scales only. The icon is the logo's C as a cave mouth with the hearth fire inside; 16 px is hand-drawn.
- **Multiplayer:** this branch has no network. The menu returns `Act::Join { name, addr, player }`; `client::connect` is the seam, a stub that fails with a plain message until the network branch replaces it. Server status shows a neutral dot, never invented numbers. Servers live in `servers.ron` beside the settings; joining remembers a server and moves it to the top.
