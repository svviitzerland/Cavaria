# Art, audio and feel

**Look:** 16 px tiles, rounded organic terrain, dark coloured outlines, small hooded folk with big silhouettes. The dark is blue-violet, never grey; light is warm. Sound is drawn as gold and teal rings. Each layer owns a hue. The Hush removes colour, so colour itself becomes the reward.

**Asset strategy:** every texture is painted by code at startup (`src/gfx/art.rs`, `terrain.rs`), so there are no licensing risks and style stays coherent. Heights are known at generation time, so every sprite gets a normal map for free. Third-party assets are the OFL font Jersey 10 and the recorded sounds, all listed in `assets/CREDITS.md`.

**The land behind** is nature seen from afar: snow mountains, wooded ridges, hills, single trees close by. Every land has its own: sand behind the dunes, bare rock and ice behind the high peaks, still water behind the fens, smoke and a red glow behind the ash fields. Each step back is paler, cooler and softer, and mist lies in the valleys. It is less bright and less sharp than anything you can touch, so people and creatures stay the clearest thing in the picture. No outlines, no buildings. Clouds take the colour of the hour. On a dry day a flock of birds crosses the sky now and then, a few pixels each, slow and never in front of anything that matters.

**Below the ground** the same holds. Close behind a cave stands broken rock, darker than the walls, with a side to the light. It falls back into the dark before a far view opens. The far views are caverns, not pictures: no level lines, no boxes, nothing cut off. The Drowned Halls and the Rust Fens are the only ones with something built in them.

**Audio:** the world sounds like itself. Dirt sounds like dirt and stone like stone: every physical sound is a real recording (`assets/sounds`, 80 short IMA ADPCM WAVs, about 2 MB, cut from CC0 packs by `scripts/build-sounds.py`; one CC-BY source, see credits). They are built into the binary and decoded once at startup by a small decoder in `src/audio/adpcm.rs`, then levelled per group in `bank.rs` so every kind of hit is about equally loud.
- *Digging* picks a recording by material (`tile_def(t).timbre`, with sand, snow, leaves and grass, tree trunks and ores handled specially). A tool too weak for the rock gives a dull clank. Placing a block is a soft thud of its material. Each hit takes a different take from its group (never the same twice in a row), with ±6% pitch and a little level variation, placed in stereo and distance like every other sound. Digging plays no notes.
- *Footsteps* follow the tile underfoot (grass, dirt, stone, wood, snow, sand).
- *Ambience* is a set of crossfaded loops driven by the mood the client builds each frame: birds by day and crickets by night on the surface, rain scaled by `weather.rain`, wind high up and in storms, cave air and drips that grow with depth, water when it is near, and thunder after each lightning strike in a storm.
- *The mixer* (`synth.rs`) plays recordings, loops and synth voices together, caps how many clips sound at once (and how many takes of one sound), shares one reverb that follows how open the surroundings are, and ends in a soft limiter.
- *Synthesis* remains only where nothing recorded fits: the Call and the ore answering it, gongs, creature growls, the villain's laugh, the bowstring, and interface clicks. These are kept soft.
- *Music* is rare. There is no score while digging. Tides and sieges have a slow drum, and now and then a few soft notes play at home. The default music volume is low.

**Feel plan for digging:** strike every 0.2 s with swing anticipation; chips in the tile's colour; cracks in stages; 2-frame hit-stop and small directional shake only on breaks of hard material and ore; drops hop, then magnet to the player with a soft pop. Forgiving movement: coyote time, jump buffer, automatic one-tile steps, corner correction.

**Comfort:** shake, flashes and Hush desaturation are adjustable. Every sound cue that matters also has a visual.
