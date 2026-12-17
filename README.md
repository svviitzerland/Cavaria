# Cavaria

> **The mountain is listening. Give it something worth hearing.**

A 2D sandbox about digging, building and looking after a small singing people. Written from scratch in Rust.

- **Sound is physical.** Every strike rings. *Call* into the dark and ore sings back through the rock, but noise also wakes creatures, loosens ceilings and stirs the deep.
- **Your stories are your tech tree.** Rescues, records, feuds and foolish accidents become *Deeds*. Weave them at the Hearth into real songs, with lyrics and a melody, that give powers and ring the bells that open each layer.
- **The Kin** have names, traits, friendships and memories. They dig what you mark, build what you plan, and follow you down.
- **Every mountain differs, and none ends.** The land is made from the seed as you travel: green wood, snow, red wood and dunes, other clans in their Holds, Dimmer warrens, sister caves underground. Six biomes, six omens, and one song carried over from your last world.
- **A miner's life.** Picks for stone, axes for wood, shovels for earth; hands are slow and cannot mine stone. Trees fall whole. The Dimmers come to steal your light, and four great beasts answer the right lure in the right country.

## Play
Needs [Rust](https://rustup.rs) 1.95 or newer and a GPU with Metal, Vulkan or DirectX 12.

```sh
cargo run --release
```

On macOS, `scripts/package-macos.sh` builds `dist/Cavaria.app`.

To play together, run a [Cavaria Server](../Cavaria-Server) and join it:

```sh
cargo run --release -- --connect 192.168.1.20:7777 --name Ada
```

| Key | Action |
|---|---|
| A D W S, Space | Move, climb any wall, jump |
| Left mouse | Dig, strike, place |
| Right mouse | Use things, background walls |
| Q | Call |
| E | Use: Hearth, stations, bells, Kin, other clans |
| H (hold) | Homeward Hymn: go home, or travel from home |
| B | Plan digging and building for the Kin |
| C T K M J L | Pack, songs, Kin, map, saga, Almanac |
| 1 to 0, wheel | Choose what you hold |

Saves, settings and exported sagas live in `~/Library/Application Support/Cavaria` (macOS), `~/.local/share/cavaria` (Linux) or `%APPDATA%\Cavaria` (Windows). Set `CAVARIA_DATA` to use another folder.

## Develop
```sh
cargo test --release                                   # rules, client, balance bots, audio
cargo clippy --all-targets -- -D warnings
cargo run --release -- shot gallery2 out.png 7         # render a scene without a window
cargo run --release -- shot ui:songs out.png           # render a panel
cargo run --release -- shot bench                      # frame time breakdown
cargo run --release -- --smoke 8                       # run the real window for 8 seconds
```

Tiles, items, recipes, creatures, biomes and goals are plain text in `assets/data`. Start with [docs/DESIGN.md](docs/DESIGN.md) and [docs/TECH.md](docs/TECH.md).

## Licence
MIT. The font is under the OFL; see [assets/CREDITS.md](assets/CREDITS.md).
