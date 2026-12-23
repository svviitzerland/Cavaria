# Art, audio and feel

**Look:** 16 px tiles, rounded organic terrain, dark coloured outlines, small hooded folk with big silhouettes. The dark is blue-violet, never grey; light is warm. Sound is drawn as gold and teal rings. Each layer owns a hue. The Hush removes colour, so colour itself becomes the reward.

**Asset strategy:** every texture is painted by code, most at startup (`src/gfx/art.rs`, `terrain.rs`), trees and far lands while the game runs (`flora/`, `vista.rs`), so there are no licensing risks and style stays coherent. Heights are known at generation time, so every sprite gets a normal map for free. Third-party assets are the OFL font Jersey 10 and the recorded sounds, all listed in `assets/CREDITS.md`.

**The land behind** is nature seen from afar: snow mountains, wooded ridges, hills, single trees close by. Every land has its own: sand behind the dunes, bare rock and ice behind the high peaks, still water behind the fens, smoke and a red glow behind the ash fields. Each step back is paler, cooler and softer, and mist lies in the valleys. It is less bright and less sharp than anything you can touch, so people and creatures stay the clearest thing in the picture. No outlines, no buildings. Clouds take the colour of the hour. On a dry day a flock of birds crosses the sky now and then, a few pixels each, slow and never in front of anything that matters.

**Below the ground** the same holds. Close behind a cave stands broken rock, darker than the walls, with a side to the light. It falls back into the dark before a far view opens. The far views are caverns, not pictures: no level lines, no boxes, nothing cut off. The Drowned Halls and the Rust Fens are the only ones with something built in them.

**Trees** are of the same family as the land behind, only near: crisp, in full colour and with all their contrast. Each one has grown by itself, and no two are alike. Bark, leaves and the build of the crown tell the kind at a glance: oak, beech, birch and pine in the green woods, maple and beech in red and gold, firs and bare birches under snow, acacias, palms and bleached wood in the dunes, leaning birches and old pines on the heath, willows, alders and mossy dead trees in the fens, stone pines on the high peaks, burnt trunks with a few green shoots in the ash. The side towards the light is bright, the heart of the crown is dark. In the wind the stem hardly moves, boughs nod and leaves flutter.

**The year** shows in everything that grows. Spring is a light yellow green with small flowers in the grass. Summer is full and deep, with a high sun and long golden evenings. In autumn the grass dries in patches and every tree turns in its own time. In winter boughs are bare, the light is pale and comes from low down, and snow lies on the ground, on roofs, bushes and boughs. It comes and goes patch by patch, stays away from fires, is thinner under trees, and keeps the steps of whoever walked there until wind and snow fill them in. Around freezing, icicles hang from the edges. Firs, palms and the ash keep what is theirs.

**Ice** is one sheet that belongs to its lake. Its underside is a smooth line, thicker at the banks, and the water touches it. There is no outline, only a fine bright edge on top. Young ice is clear and dark and mirrors a little of the sky. With the winter it gets a white, scratched crust with snow on it, and below that it stays clear and lets the light through greenish blue, with branching veins and rows of flat bubbles. In the thaw it turns grey. Around a hole lie the pieces that were broken out of it, the water stands a little lower and is dark, and slush closes in on it from the rim. A melted hole is a bowl with no pieces around it. Less daylight comes through under old ice and snow, and a hole lets a shaft of it down.

**In the water** weeds grow in patches and lean with it, tall and green in summer, brown and low in winter. A fish now and then passes as a shadow.

**A fish on the line** shows its mood without a word, and begins to before it comes (`gfx/signs.rs`).
- *Run:* it coils like a bow, then a wave goes before its nose, and the reel buzzes.
- *Dive:* nose down, bubbles, rings that close in on the water. The rod is dragged down and creaks.
- *Sulk:* a cloud of mud over the bed, and something heavy shifting in it.
- *Jump:* the water swells over it, with a rush from below.
- *Thrash:* white water and slaps. The line hums.
- *Turn:* it swims at you, and the line hangs loose and flutters.
- *Rest:* on its side with its pale belly up, slow rings, a quiet lapping.

The fish is a drawn body with a spine that bends (`gfx/fish.rs`). The rod is one pixel thin and bends with the pull. With no line out the float dangles from its tip (`gfx/angling.rs`).

**People in the weather** show it before any number does. In the cold their breath hangs white in the air, each at their own pace, and they hug themselves, shiver, stamp and blow on their hands. In the heat they sweat, pant and fan themselves. Coat, flap hat and straw hat are parts of the same moving figure (`gfx/clothes.rs`), so they bend with every pose, and a coat keeps the colour of the person in it.

**Audio:** the world sounds like itself. Dirt sounds like dirt and stone like stone: every physical sound is a real recording (`assets/sounds`, 80 short IMA ADPCM WAVs, about 2 MB, cut from CC0 packs by `scripts/build-sounds.py`; one CC-BY source, see credits). They are built into the binary and decoded once at startup by a small decoder in `src/audio/adpcm.rs`, then levelled per group in `bank.rs` so every kind of hit is about equally loud.
- *Digging* picks a recording by material (`tile_def(t).timbre`, with sand, snow, leaves and grass, tree trunks and ores handled specially). A tool too weak for the rock gives a dull clank. Placing a block is a soft thud of its material. Each hit takes a different take from its group (never the same twice in a row), with ±6% pitch and a little level variation, placed in stereo and distance like every other sound. Digging plays no notes.
- *Footsteps* follow the tile underfoot (grass, dirt, stone, wood, snow, sand).
- *Ambience* is a set of crossfaded loops driven by the mood the client builds each frame: birds by day and crickets by night on the surface (the birds go to rest over the last minute of light, then the crickets begin), fewer as it gets cold and none in winter, rain scaled by `weather.rain`, wind high up and in storms, snow that is only heard as wind, cave air and drips that grow with depth, water when it is near, and thunder after each lightning strike in a storm.
- *Ice* groans low under a weight and then cracks sharply, so the ear knows how much time is left. It fizzes at a flame.
- *The Ice Auger* is teeth shaving ice, a turn at a time.
- *The mixer* (`synth.rs`) plays recordings, loops, synth voices and the score together, caps how many clips sound at once (and how many takes of one sound), shares one reverb that follows how open the surroundings are, and ends in a soft limiter.
- *Synthesis* remains only where nothing recorded fits: the Call and the ore answering it, gongs, creature growls, the villain's laugh, the bowstring, and interface clicks. These are kept soft.
- *Music* is a guest. A piece is written note by note (`assets/music`), begins where it fits, and is mostly followed by two to five minutes of silence. It is heard at about -29 LUFS with the usual settings: as loud as the birds, well under digging and steps. Tides have a slow drum instead.
- *When it plays* is decided by the director (`director.rs`), from the places in `assets/data/score.ron`. The title screen opens with its own piece. On the land each quiet night has one, soon after dark, and a day may have one that is over before the evening. Under the ground it follows how deep one is, and some pieces belong to snow country and to the winter. Never the same piece twice in a row, and the first time the one made for that hour goes first.
- *When it goes:* a tide, a raid, a siege, a great hunter, a loss, a high Stir and the Hush end it over a few seconds, and it stays away for a while. A gong, a roar or a horn stands alone. With a foe in sight, or while the deep breathes, it only steps back. It never stops at once.
- *How it is made:* a small band plays from pages of text ([MUSIC.md](MUSIC.md)): felt piano, muted strings, guitar, harp and celesta. Every instrument is worked out from what happens in the real one (hammer and felt, bow and string, wood and air), and all sit in one hall. That is too much work for the sound thread, so a thread of its own (`score.rs`) plays some seconds ahead into a ring, and the sound thread copies from it. If it is ever late the piece dies away softly and comes back when enough is ready. The thread sleeps while nothing plays.
- *Chimes are in its key.* The Call, the ore that answers and the small fanfares are made of five notes. They belong to the layer, the deeper the lower, and to the piece while one plays.
- *Listening without a sound card:* `cavaria shot listen:<scene> out.wav <seed> <seconds>` runs the whole client and writes what a player would hear (scenes: title, day, evening, night, dig, deep, tide, stir). It prints when each piece begins and ends.

**Feel plan for digging:** strike every 0.2 s with swing anticipation; chips in the tile's colour; cracks in stages; 2-frame hit-stop and small directional shake only on breaks of hard material and ore; drops hop, then magnet to the player with a soft pop. Forgiving movement: coyote time, jump buffer, automatic one-tile steps, corner correction.

**Comfort:** shake, flashes and Hush desaturation are adjustable. Every sound cue that matters also has a visual.
