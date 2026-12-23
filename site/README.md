# Cavaria wiki

The game's guide and wiki for GitHub Pages. Plain HTML, CSS and a little JavaScript. No build step, no frameworks, nothing loaded from other sites except the GitHub releases list for the Download button. Open `index.html` through any static server and it works, offline too.

## What is where
| Path | What |
|---|---|
| `*.html` | The pages, in English. Written by `tools/pages.py`. |
| `js/id.js` | Indonesian for the pages, loaded only when a visitor picks ID. Also written by `tools/pages.py`. |
| `js/site.js` | Language switch, menu, search (Ctrl K or Cmd K, or `/`) and crisp sprite scaling. |
| `fonts/` | Jersey 10, the game's pixel font, cut to Latin as woff2. OFL. |
| `js/download.js` | The Download buttons and `download.html?os=windows` (or `macos`, `linux`, `mac-arm`, `mac-intel`, `linux-arm`): finds the system, the Mac chip when the browser tells, and the newest release, alphas and betas included. |
| `releases.json` | The newest releases, written by the Pages deploy. A fallback when the GitHub API is busy. Not in git. |
| `img/os/` | Pixel OS icons, drawn by `tools/make-download-icons.py` (which also draws the README buttons). |
| `js/catalog.js` | Items, blocks, creatures and recipes, drawn from `data/`. |
| `js/pages.js` | Keys, roles, clans, layers, omens and places, from `data/`. |
| `js/music.js` | The four pieces on the start page. A file loads only when somebody presses play. |
| `data/*.json` | Exported by the game. Do not edit by hand. |
| `img/icons/` | Item, tile and creature art, exported by the game at its own pixel size. |
| `img/shots/` | Pictures drawn by the game's headless shot tool, 1200 and 600 wide. |
| `audio/` | The four pieces of music, about 1 MB each. Made by `tools/make-music.py`. |
| `video/` | The film of one minute on the start page, 1280x720, and its cover. Only its first bytes load before somebody presses play. |
| `img/logo/` | Logo, icons and the social card. |

## Update the data
Whenever items, tiles, creatures, recipes change, run from the repository root:

```sh
cargo build --release
./target/release/cavaria export-wiki site
```

This rewrites `site/data/` and `site/img/icons/` from the game itself, so the wiki never drifts from the rules.

## Update the pictures
Needs Python with Pillow. Every picture is a staged scene of `src/shot/show.rs`, drawn by the game:

```sh
python3 site/tools/make-shots.py             # all of them
python3 site/tools/make-shots.py hero deep   # only some
python3 site/tools/make-shots.py --readme    # the pictures in docs/img
```

The table at the top of the script says which scene, world and day of the year each picture shows.

## Update the music
Needs ffmpeg. The four pieces come from `assets/music/` and are played by the game's own band:

```sh
python3 site/tools/make-music.py
```

## Change the text
Edit `site/tools/pages.py`, then run `python3 site/tools/pages.py`. Each piece of text is written once as `[[key::English::Indonesian]]`. Costs, the calendar of the seasons and the table of fish are read from the game's data. The English goes into the HTML, the Indonesian into `js/id.js`. The script stops on an em dash, en dash or semicolon in visible text. Text drawn from data has its two languages in `js/catalog.js` and `js/pages.js`.

The script also stamps every css and js link with `?v=` and a hash of the file, so a visitor never gets new pages with an old cached stylesheet. Run it again after editing any file in `css/` or `js/`.

Writing rules: short plain sentences, no em dashes, no semicolons in visible text. Game names (items, creatures, places) stay as they are in the game.

## Preview
```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory site
```
Then open http://127.0.0.1:8000. Add `?lang=id` to a link to open it in Indonesian.

## Deploy
`.github/workflows/pages.yml` publishes `site/` with `actions/upload-pages-artifact` and `actions/deploy-pages` on every push to `main` that touches `site/`, and after every release (the Release workflow starts it). In the repository settings, set Pages to deploy from GitHub Actions once.
