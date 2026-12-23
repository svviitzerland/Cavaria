# Technical design

## Engine choice
| Option | For | Against |
|---|---|---|
| Bevy 0.20 | Ecosystem, ECS | Breaking changes every few months, long compiles, a custom deferred 2D lighting path still has to be written |
| macroquad 0.4 | Simple, fast builds | OpenGL on macOS, no multi-target rendering, hard to render without a window |
| **wgpu 31 + winit 0.30 (chosen)** | Native Metal/Vulkan/DX12, full control of lighting, *renders to PNG without a window* so the game can be tested automatically | More code to own |

Audio goes through our own mixer on cpal 0.18: recorded clips (IMA ADPCM WAVs built into the binary, decoded at startup by `src/audio/adpcm.rs`), ambience loops, and synth voices for magic, chimes and the sparse score.

## Structure
- `sim/`: the whole game, no graphics or audio. Fixed 60 Hz, deterministic, unit tested. Plain vectors of structs, no ECS: entity counts are in the hundreds.
- `gfx/`: renderer, procedural atlas, lighting, scene drawing, particles.
- `audio/`: recorded clips, ambience, synth voices, reverb and the sparse score.
- `ui/`: immediate-mode widgets, HUD, panels.
- `app.rs`: window, input, screens. `shot.rs`: headless scenarios that write PNGs.
- `assets/data/*.ron`: tiles, items, recipes, creatures, traits, goals, events, biomes. Embedded in the binary and validated by tests.

The sim talks outwards only through a queue of `Fx` events; the client talks inwards only through an `Input` struct and `Command`s.

## Frame
1. CPU flood-fill light (RGB, tile resolution, view plus margin).
2. G-buffer at art resolution: albedo, normal + ore mask, emissive.
3. Composite: parallax background, light sampled bicubically, normals lit from the light gradient, contact shadow, water, echo rings.
4. Bloom chain, then upscale with sub-pixel camera, grade, Hush desaturation.
5. UI at native resolution.

## Targets
60 fps at 1440p on an integrated GPU. Simulation under 2 ms, light under 1 ms, scene building under 2 ms per frame. World generation under 2 s. Saves under 1 MB and 100 ms.

## The year
- `sim/season.rs` works out `World::now` every 10 ticks: the season, the length of the day, the odds of rain, how fast things grow, and for each land the warmth of the air and the frost in its water. It is a pure function of the seed and the time, so guests work it out themselves and nothing of it is saved. The curves are data (`assets/data/seasons.ron`): twelve values a year with a smooth line between them.
- `sim/clime.rs` answers how warm a spot is and what the sky brings there. `sim/growth.rs` says what grows, how fast, and what the frost takes.
- `sim/waters.rs` finds the place of each water from the seed alone and shapes its banks into the ground line, before anything else is dug.
- `sim/ice.rs` looks at two columns of every region in memory each tick and moves each one step towards the ice it should have. Ground that comes into memory is brought up to the day at once.

## Saves
postcard + lz4 with a magic number and version, `Ext` as named RON fields; written to a temporary file and renamed. Autosave every morning. See DECISIONS.md, "Saves".
