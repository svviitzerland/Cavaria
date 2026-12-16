# Art, audio and feel

**Look:** 16 px tiles, rounded organic terrain, dark coloured outlines, small hooded folk with big silhouettes. The dark is blue-violet, never grey; light is warm. Sound is drawn as gold and teal rings. Each layer owns a hue. The Hush removes colour, so colour itself becomes the reward.

**Asset strategy:** everything is generated in code or drawn as text sprites in `assets/sprites.txt`, so there are no licensing risks and style stays coherent. Heights are known at generation time, so every sprite gets a normal map for free. The only third-party asset is the OFL font Jersey 10 (`assets/CREDITS.md`).

**Audio:** fully synthesised. Material timbres (wood knock, stone tick, metal and crystal bells) on a pentatonic scale chosen per layer, so any digging is in tune with the music. Generative ambient score that thins out when Stir rises. Reverb follows how open the surroundings are. Songs are sung by formant voices.

**Feel plan for digging:** strike every 0.2 s with swing anticipation; chips in the tile's colour; cracks in stages; note rises with Flow; 2-frame hit-stop and small directional shake only on breaks of hard material and ore; drops hop, then magnet to the player with a soft pop. Forgiving movement: coyote time, jump buffer, automatic one-tile steps, corner correction.

**Comfort:** shake, flashes and Hush desaturation are adjustable. Every sound cue that matters also has a visual.
