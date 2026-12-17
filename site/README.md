# Cavaria wiki

The game's guide and wiki for GitHub Pages. Plain HTML, CSS and a little JavaScript. No build step, no frameworks, nothing loaded from other sites. Open `index.html` through any static server and it works, offline too.

## What is where
| Path | What |
|---|---|
| `*.html` | The pages, in Indonesian. Written by `tools/pages.py`. |
| `js/en.js` | English for the pages. Also written by `tools/pages.py`. |
| `js/site.js` | Theme, language switch and search (Ctrl K or Cmd K, or `/`). |
| `js/catalog.js` | Items, blocks, creatures and recipes, drawn from `data/`. |
| `js/pages.js` | Keys, roles, clans, layers, omens and places, from `data/`. |
| `data/*.json` | Exported by the game. Do not edit by hand. |
| `img/icons/` | Item, tile and creature art, exported by the game at its own pixel size. |
| `img/shots/` | Screenshots rendered by the game's headless shot tool. |
| `img/logo/` | Logo, icons and the social card. |

## Update the data
Whenever items, tiles, creatures, recipes change, run from the repository root:

```sh
cargo build --release
./target/release/cavaria export-wiki site
```

This rewrites `site/data/` and `site/img/icons/` from the game itself, so the wiki never drifts from the rules.

## Update the screenshots
Needs ImageMagick (`magick`) and `cwebp`:

```sh
python3 site/tools/make-shots.py          # all of them
python3 site/tools/make-shots.py hero     # only the hero
```

It also refreshes the README pictures in `docs/img/`.

## Change the text
Edit `site/tools/pages.py`, then run `python3 site/tools/pages.py`. Each piece of text is written once as `[[key::Indonesian::English]]`. The Indonesian goes into the HTML, the English into `js/en.js`. Text drawn from data has its two languages in `js/catalog.js` and `js/pages.js`.

Writing rules: short plain sentences, no em dashes, no semicolons in visible text. Game names (items, creatures, places) stay as they are in the game.

## Preview
```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory site
```
Then open http://127.0.0.1:8000. Add `?lang=en` or `?theme=light` to a link to choose the language or theme.

## Deploy
`.github/workflows/pages.yml` publishes `site/` with `actions/upload-pages-artifact` and `actions/deploy-pages` on every push to `main` that touches `site/`. In the repository settings, set Pages to deploy from GitHub Actions once.
