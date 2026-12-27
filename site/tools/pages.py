#!/usr/bin/env python3
"""Writes the site's HTML pages and the Indonesian dictionary from one source.

Every page is plain static HTML in English. A marker `[[key::English::Indonesian]]` as the whole
content of an element becomes `data-i18n="key"`, and `attr="{{key::English::Indonesian}}"` does the
same for one attribute. The Indonesian side is collected into js/id.js, which site.js loads and swaps
in when a visitor picks ID.

    python3 site/tools/pages.py      # from the repository root, after editing this file
"""
import hashlib
import json
import os
import re

SITE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ID = {}
REPO = "https://github.com/svviitzerland/Cavaria"
URL = "https://svviitzerland.github.io/Cavaria/"


def data(name):
    with open(os.path.join(SITE, "data", f"{name}.json")) as f:
        return json.load(f)


def count(name):
    return len(data(name))


NAME = {i["id"]: i["name"] for i in data("items")}


def cost(out, which=0):
    """What a recipe takes, in English and Indonesian: numbers in a text come from the game, so they never go stale."""
    needs = [f"{n} {NAME[i]}" for i, n in [r for r in data("recipes") if r["out"] == out][which]["needs"]]
    return tuple(needs[0] if len(needs) == 1 else f'{", ".join(needs[:-1])} {word} {needs[-1]}' for word in ("and", "dan"))


def rules(name):
    """One of the game's own data files."""
    with open(os.path.join(os.path.dirname(SITE), "assets", "data", f"{name}.ron")) as f:
        return f.read()


def quarter(row, low=None):
    """A line of the year (seasons.ron) as 0 to 3 for spring, summer, autumn and winter, against its fullest season."""
    line = [float(v) for v in re.search(rf"^\s*{row}:\s*\(([^)]*)\)", rules("seasons"), re.M)[1].split(",") if v.strip()]
    mean = [sum(line[k:k + 3]) / 3 for k in range(0, 12, 3)]
    low = 0 if low is None else min(mean) + low * (max(mean) - min(mean))
    return [round(3 * (m - low) / (max(mean) - low)) for m in mean]


# page, icon, English, Indonesian, English line, Indonesian line
NAV = [
    ("start", "i_workbench", "Start", "Mulai", "The first 10 minutes", "10 menit pertama"),
    ("controls", "i_torch", "Controls", "Kontrol", "Keys and mouse", "Tombol dan mouse"),
    ("chat", "i_horn_bone", "Chat", "Chat", "Talk and commands", "Ngobrol dan perintah"),
    ("items", "i_pick_copper", "Items", "Item", "Tools, gear, food", "Alat, perlengkapan, makanan"),
    ("blocks", "t_copper", "Blocks", "Blok", "Stone, ore, plants", "Batu, bijih, tanaman"),
    ("creatures", "c_woolback", "Creatures", "Makhluk", "Beasts and thieves", "Hewan dan pencuri"),
    ("recipes", "i_planks", "Recipes", "Resep", "What you can make", "Yang bisa dibuat"),
    ("colony", "i_garb_miner", "Colony", "Koloni", "Jobs, homes, raids", "Tugas, rumah, serangan"),
    ("kin", "i_tea", "Kin", "Kin", "Moods, trips, goodbyes", "Suasana hati, perjalanan"),
    ("world", "t_trunk", "World", "Dunia", "Lands, layers, places", "Negeri, lapisan, tempat"),
    ("year", "t_flower", "Seasons", "Musim", "Harvest, lakes, ice", "Panen, danau, es"),
]
GUIDE = ["start", "controls", "chat", "colony", "kin", "world", "year"]
WIKI = ["items", "blocks", "creatures", "recipes"]


def svg(path, fill=False):
    paint = 'fill="currentColor"' if fill else 'fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"'
    return f'<svg viewBox="0 0 24 24" {paint} aria-hidden="true">{path}</svg>'


SEARCH_SVG = svg('<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>')
MENU_SVG = svg('<path d="M4 7h16M4 12h16M4 17h16"/>')
CLOSE_SVG = svg('<path d="M6 6l12 12M18 6 6 18"/>')
DOWN_SVG = svg('<path d="M12 4v11m-5-5 5 5 5-5M5 20h14"/>')
BOOK_SVG = svg('<path d="M4 5a2 2 0 0 1 2-2h13v15H6a2 2 0 0 0-2 2zM4 20a2 2 0 0 0 2 2h13v-4"/>')
ARROW_SVG = svg('<path d="M5 12h14m-6-6 6 6-6 6"/>')
LEFT_SVG = svg('<path d="m15 6-6 6 6 6"/>')
RIGHT_SVG = svg('<path d="m9 6 6 6-6 6"/>')
CHEVRON_SVG = svg('<path d="m6 9 6 6 6-6"/>')
TAG_SVG = svg('<path d="M3 12V4h8l10 10-8 8z"/><circle cx="7.5" cy="8.5" r="1.5"/>')
PLAY_SVG = '<svg class="on" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M8 5v14l11-7z"/></svg>'
PAUSE_SVG = '<svg class="off" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z"/></svg>'
GITHUB_SVG = svg('<path d="M12 2a10 10 0 0 0-3.2 19.5c.5.1.7-.2.7-.5v-1.7c-2.8.6-3.4-1.2-3.4-1.2-.5-1.2-1.1-1.5-1.1-1.5-.9-.6.1-.6.1-.6 1 .1 1.5 1 1.5 1 .9 1.5 2.4 1.1 3 .8.1-.6.4-1.1.6-1.3-2.2-.3-4.6-1.1-4.6-5 0-1.1.4-2 1-2.7-.1-.3-.4-1.3.1-2.7 0 0 .8-.3 2.8 1a9.6 9.6 0 0 1 5 0c1.9-1.3 2.8-1 2.8-1 .5 1.4.2 2.4.1 2.7.6.7 1 1.6 1 2.7 0 3.9-2.3 4.7-4.6 5 .4.3.7.9.7 1.9V21c0 .3.2.6.7.5A10 10 0 0 0 12 2z"/>', fill=True)


def icon(name, box=32, cls=""):
    """A game sprite, scaled by whole steps to fit `box` (see fitIcons in site.js)."""
    return f'<img class="px fit{" " + cls if cls else ""}" src="img/icons/{name}.png" alt="" data-box="{box}" width="{box}" height="{box}" loading="lazy" decoding="async">'


def head(page, title_en, title_id, desc):
    title = "Cavaria: a 2D mining and colony game" if page == "index" else f"{title_en} · Cavaria wiki"
    ID[f"title.{page}"] = "Cavaria: game 2D tentang menambang dan koloni" if page == "index" else f"{title_id} · Wiki Cavaria"
    cur = ' aria-current="page"'
    links = "\n".join(f'      <a href="{p}.html"{cur if p == page else ""}><span>[[nav.{p}::{en}::{id_}]]</span></a>'
                      for p, _, en, id_, _, _ in NAV)
    tiles = "\n".join(
        f'    <a href="{p}.html"{cur if p == page else ""}><span class="ico">{icon(ic, 32)}</span><span><b>[[nav.{p}::{en}::{id_}]]</b><small>[[sub.{p}::{se}::{si}]]</small></span></a>'
        for p, ic, en, id_, se, si in NAV)
    canonical = URL if page == "index" else f"{URL}{page}.html"
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title data-i18n-title="title.{page}">{title}</title>
<meta name="description" content="{desc}">
<meta name="theme-color" content="#120d1a">
<link rel="canonical" href="{canonical}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Cavaria">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{desc}">
<meta property="og:url" content="{canonical}">
<meta property="og:image" content="{URL}img/logo/social.png">
<meta property="og:locale" content="en_US">
<meta property="og:locale:alternate" content="id_ID">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" type="image/png" sizes="32x32" href="img/logo/icon-32.png">
<link rel="icon" type="image/png" sizes="512x512" href="img/logo/icon-512.png">
<link rel="apple-touch-icon" href="img/logo/icon-256.png">
<link rel="preload" href="fonts/jersey10.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="css/site.css">
<script>try{{var d=document.documentElement,l=new URLSearchParams(location.search).get("lang")||localStorage.getItem("lang");if(l==="id"){{d.lang="id";d.classList.add("swap")}}}}catch(e){{}}</script>
<script src="js/site.js" defer></script>
</head>
<body data-page="{page}">
<a class="skip" href="#main">[[skip::Skip to content::Langsung ke isi]]</a>
<header class="top{' over' if page == 'index' else ''}" id="top">
  <div class="wrap bar">
    <a class="brand" href="./" aria-label="{{{{home::Cavaria home::Beranda Cavaria}}}}"><img class="px" src="img/logo/logo@2x.png" alt="Cavaria" width="145" height="32"></a>
    <nav class="links" aria-label="{{{{nav.label::Main menu::Menu utama}}}}">
{links}
    </nav>
    <div class="tools">
      <button class="ibtn" type="button" data-search aria-label="{{{{search.open::Search the wiki::Cari di wiki}}}}">{SEARCH_SVG}<kbd>/</kbd></button>
      <button class="ibtn lang" type="button" data-lang aria-label="{{{{lang.switch::Baca dalam Bahasa Indonesia::Read in English}}}}"><span data-i18n="lang.other">ID</span></button>
      <a class="btn gold get" href="index.html#download">{DOWN_SVG}<span>[[nav.get::Download::Unduh]]</span></a>
      <button class="ibtn burger" type="button" data-menu aria-label="{{{{menu.open::Open menu::Buka menu}}}}" aria-controls="menu" aria-expanded="false">{MENU_SVG}</button>
    </div>
  </div>
</header>
<dialog class="menu" id="menu" aria-label="{{{{nav.label::Main menu::Menu utama}}}}">
  <div class="menu-head">
    <a class="brand" href="./"><img class="px" src="img/logo/logo@2x.png" alt="Cavaria" width="145" height="32"></a>
    <button class="ibtn" type="button" data-close aria-label="{{{{menu.close::Close menu::Tutup menu}}}}">{CLOSE_SVG}</button>
  </div>
  <button class="menu-search" type="button" data-search>{SEARCH_SVG}<span>[[search.ph2::Search items, blocks, creatures::Cari item, blok, makhluk]]</span></button>
  <nav class="menu-grid" aria-label="{{{{nav.label::Main menu::Menu utama}}}}">
{tiles}
  </nav>
  <div class="menu-foot">
    <button class="btn ghost" type="button" data-lang><span data-i18n="lang.name">Bahasa Indonesia</span></button>
    <a class="btn gold" href="index.html#download">{DOWN_SVG}<span>[[nav.get::Download::Unduh]]</span></a>
  </div>
</dialog>
"""


def foot():
    def col(key, en, id_, pages):
        links = "".join(f'<li><a href="{p}.html">[[nav.{p}::{e}::{i}]]</a></li>' for p, _, e, i, _, _ in NAV if p in pages)
        return f'<nav aria-label="{{{{foot.{key}::{en}::{id_}}}}}"><h2 class="ft">[[foot.{key}::{en}::{id_}]]</h2><ul>{links}</ul></nav>'
    return f"""<footer class="foot">
  <div class="wrap foot-grid">
    <div class="foot-brand">
      <img class="px" src="img/logo/logo@2x.png" alt="Cavaria" width="145" height="32" loading="lazy">
      <p>[[foot.what::A 2D mining and colony game.::Game 2D tentang menambang dan koloni.]]</p>
      <p class="dim">[[foot.data::Every number here comes from the game's own data.::Semua angka di sini diambil dari data game.]]</p>
    </div>
    {col("guide", "Guide", "Panduan", GUIDE)}
    {col("wiki", "Wiki", "Wiki", WIKI)}
    <nav aria-label="{{{{foot.project::Project::Proyek}}}}"><h2 class="ft">[[foot.project::Project::Proyek]]</h2><ul>
      <li><a href="{REPO}">GitHub</a></li>
      <li><a href="{REPO}/releases">[[foot.releases::Releases::Rilis]]</a></li>
      <li><a href="{REPO}/issues">[[foot.issues::Report a bug::Laporkan bug]]</a></li>
    </ul></nav>
  </div>
  <div class="wrap foot-small"><span>[[foot.license::Code under MIT. Font Jersey 10 under OFL.::Kode MIT. Font Jersey 10 OFL.]]</span><a href="#top">[[foot.top::Back to top::Kembali ke atas]]</a></div>
</footer>
<dialog class="palette" id="palette" aria-label="{{{{search.open::Search the wiki::Cari di wiki}}}}">
  <label class="field">{SEARCH_SVG}<input type="search" autocomplete="off" spellcheck="false" placeholder="{{{{search.ph::Search items, blocks, creatures, pages::Cari item, blok, makhluk, halaman}}}}" aria-controls="palette-list"><button class="ibtn" type="button" data-close aria-label="{{{{search.close::Close search::Tutup pencarian}}}}">{CLOSE_SVG}</button></label>
  <ul id="palette-list" role="listbox"></ul>
  <div class="hint">[[search.hint::↑ ↓ to choose, Enter to open, Esc to close::↑ ↓ untuk memilih, Enter untuk membuka, Esc untuk menutup]]</div>
</dialog>
</body>
</html>
"""


def pic(name, sizes, alt_key, alt_en, alt_id, eager=False):
    lazy = "" if eager else ' loading="lazy"'
    return (f'<picture><source type="image/webp" srcset="img/shots/{name}-600.webp 600w, img/shots/{name}.webp 1200w" sizes="{sizes}">'
            f'<img src="img/shots/{name}-600.webp" width="600" height="338" alt="{{{{alt.{alt_key}::{alt_en}::{alt_id}}}}}"{lazy} decoding="async"></picture>')


def shot(name, caption, alt, note=None, sizes="(max-width: 700px) 100vw, 400px"):
    """A picture with its name and, if there is more to say, a line under it. Texts are (English, Indonesian)."""
    more = f"<small>[[capn.{name}::{note[0]}::{note[1]}]]</small>" if note else ""
    return f"""<figure class="shot">
  {pic(name, sizes, name, *alt)}
  <figcaption><span>[[cap.{name}::{caption[0]}::{caption[1]}]]</span>{more}</figcaption>
</figure>"""


# The picture behind each page's title.
BANNER = {"start": "colony", "ctl": "fell", "chat": "chat", "items": "green", "blocks": "deep", "mobs": "beasts", "recipes": "snow",
          "colony": "raid", "kin": "fireside", "world": "land_fens", "year": "year_autumn", "nf": "deep"}
KICKER = {"start": ("Guide", "Panduan"), "ctl": ("Guide", "Panduan"), "chat": ("Guide", "Panduan"), "colony": ("Guide", "Panduan"), "kin": ("Guide", "Panduan"),
          "world": ("Guide", "Panduan"), "year": ("Guide", "Panduan"), "nf": ("404", "404")}


def page_head(eyebrow_icon, key, eyebrow_id, eyebrow_en, h1_id, h1_en, lead_id, lead_en):
    ke, ki = KICKER.get(key, ("Wiki", "Wiki"))
    bg = BANNER.get(key, "colony")
    return f"""<section class="head">
  <picture class="head-art"><source type="image/webp" srcset="img/shots/{bg}-600.webp 600w, img/shots/{bg}.webp 1200w" sizes="100vw"><img src="img/shots/{bg}-600.webp" alt="" width="600" height="338" fetchpriority="high"></picture>
  <div class="wrap head-in">
    <span class="slot big">{icon(eyebrow_icon, 48)}</span>
    <div>
      <p class="kicker">[[{key}.eyebrow::{ke}::{ki}]]</p>
      <h1>[[{key}.h1::{h1_en}::{h1_id}]]</h1>
      <p class="lead">[[{key}.lead::{lead_en}::{lead_id}]]</p>
    </div>
  </div>
</section>"""


# ---------------------------------------------------------------- home

FEATURES = [
    # shot, icon, key, kicker, heading, line, link page, link text
    ("fell", "i_axe_copper", "f.dig", ("Dig", "Gali"), ("Dig through anything", "Gali apa saja"),
     ("Picks for stone, axes for wood, shovels for earth. Trees fall whole and you can climb any wall.",
      "Beliung untuk batu, kapak untuk kayu, sekop untuk tanah. Pohon roboh utuh dan semua dinding bisa dipanjat."),
     "blocks", ("Blocks and ore", "Blok dan bijih")),
    ("colony", "i_garb_miner", "f.kin", ("Lead", "Pimpin"), ("Lead a crew of Kin", "Pimpin para Kin"),
     ("Give each Kin a job, mark what to dig and build, and hand out tools. Take over any one of them.",
      "Beri tiap Kin tugas, tandai galian dan bangunan, lalu bagikan alat. Kamu bisa mengendalikan Kin mana saja."),
     "colony", ("Run a colony", "Mengurus koloni")),
    ("fireside", "i_tea", "f.life", ("Live", "Hidup"), ("Everyone is someone", "Semua punya cerita"),
     ("No two Kin are alike. They joke, tire, quarrel and make up, and come to you when they want something. When one dies, the others say goodbye.",
      "Tidak ada dua Kin yang sama. Mereka bercanda, lelah, bertengkar lalu berbaikan, dan datang kepadamu kalau ingin sesuatu. Saat ada yang mati, teman-temannya melepas kepergiannya."),
     "kin", ("The life of the Kin", "Kehidupan para Kin")),
    ("lake_winter", "i_ice", "f.year", ("Seasons", "Musim"), ("Live through the year", "Jalani empat musim"),
     ("A year has 24 days. The woods turn, snow falls and the lakes freeze over. Nothing grows outside in winter, so fill the Stores in time.",
      "Setahun ada 24 hari. Daun berubah warna, salju turun dan danau membeku. Di musim dingin tidak ada yang tumbuh di luar, jadi isi Stores sebelum terlambat."),
     "year", ("Seasons, lakes and ice", "Musim, danau dan es")),
    ("raid", "t_hearth", "f.hearth", ("Defend", "Bertahan"), ("Keep your homes safe", "Jaga rumahmu"),
     ("Dimmers come to rob your storerooms and homes. The Hush rises at night. Light, walls and friends keep you safe.",
      "Dimmer datang merampok gudang dan rumahmu. Hush muncul di malam hari. Cahaya, dinding dan teman menjagamu."),
     "colony", ("Raids and defences", "Serangan dan pertahanan")),
    ("deep", "t_seal_shrine", "f.deep", ("Descend", "Turun"), ("Go deeper", "Turun lebih dalam"),
     ("Stone gets harder and ore gets better. Make a seal key, hold its shrine, and open the next layer. There is no bottom.",
      "Batu makin keras dan bijih makin bagus. Buat kunci segel, jaga kuilnya, dan buka lapisan berikutnya. Tidak ada dasarnya."),
     "world", ("Layers and places", "Lapisan dan tempat")),
    ("land_heath", "t_trunk", "f.world", ("Explore", "Jelajahi"), ("A world without end", "Dunia tanpa ujung"),
     ("Eight lands, each with its own animals, weather and trees. Even the mountains far behind them come from your seed, so no two worlds look the same.",
      "Delapan negeri, masing-masing dengan hewan, cuaca dan pohonnya sendiri. Gunung di kejauhan pun dibuat dari seed, jadi tidak ada dua dunia yang tampak sama."),
     "world", ("Lands and views", "Negeri dan pemandangan")),
]

FEAT_ALT = {
    "fell": ("A tall autumn tree falling", "Pohon musim gugur yang tinggi sedang roboh"),
    "colony": ("The Kin cooking, chopping and digging under the house", "Para Kin memasak, menebang dan menggali di bawah rumah"),
    "fireside": ("The Kin by the campfire in the evening. Two dance, others clap and laugh, one sulks",
                 "Para Kin di sekitar api unggun pada malam hari. Dua menari, yang lain bertepuk tangan dan tertawa, satu merajuk"),
    "lake_winter": ("Drilling a hole into the ice of a frozen lake", "Mengebor lubang di es danau yang membeku"),
    "raid": ("Dimmers storming the house on a rainy night", "Para Dimmer menyerbu rumah di malam hujan"),
    "deep": ("Miners at every level of a deep shaft, striking ore", "Penambang di setiap tingkat sumur tambang, memukul bijih"),
    "land_heath": ("Three travellers on the purple heath, a white cliff and the sea far behind them",
                   "Tiga pengelana di padang heath yang ungu, jauh di belakangnya tebing putih dan laut"),
}

GALLERY = [
    ("angler", "A big trout leaping at the end of the line", "Ikan trout besar melompat di ujung senar", "Big fish fight back", "Ikan besar melawan"),
    ("beasts", "The crew fighting the Moth Regent at night", "Para Kin melawan Moth Regent di malam hari", "Great beasts", "Monster besar"),
    ("cave_glowmoss", "Three miners by a fire in a cavern of glowing mushrooms", "Tiga penambang di dekat api, di gua berisi jamur bercahaya", "Caverns", "Gua-gua besar"),
    ("snow", "A pine falling in the snow", "Pohon pinus roboh di tengah salju", "Snow country", "Negeri salju"),
    ("farewell", "A white light rising from a fallen Kin, two friends beside it", "Cahaya putih naik dari Kin yang gugur, dua temannya di sampingnya", "A goodbye", "Perpisahan"),
    ("dunes", "The Dune Maw rising out of the sand", "Dune Maw muncul dari pasir", "Dunes", "Gurun"),
    ("green", "The crew fighting the Thunderhog in the green woods", "Para Kin melawan Thunderhog di hutan hijau", "Green woods", "Hutan hijau"),
]

# The four pieces of music (tools/make-music.py): file, name as its page in assets/music has it, when it is heard.
MUSIC = [
    ("title", "Home", "Opens the game.", "Pembuka game."),
    ("day", "A path over the hill", "By day, and in the first layers below.", "Siang hari, dan di lapisan pertama di bawah tanah."),
    ("evening", "Evening", "In the last light, and by the fire.", "Saat hari mulai gelap, dan di dekat api."),
    ("night", "Night", "After dark, in the snow, and deep down.", "Setelah gelap, di tengah salju, dan jauh di bawah."),
]


# Every build: key for download.js, system icon, name, and the small line under it.
BUILDS = [("windows", "windows", "Windows", ".exe"),
          ("mac-arm", "macos", "macOS", "Apple silicon .dmg"),
          ("mac-intel", "macos", "macOS", "Intel .dmg"),
          ("linux", "linux", "Linux", "x86_64 .AppImage"),
          ("linux-arm", "linux", "Linux", "ARM .AppImage")]


def os_button(href, ico, name, small, attr=""):
    return (f'          <a class="btn big os-btn" href="{href}"{attr}><img class="px" src="img/os/{ico}.png" alt="" width="32" height="32">'
            f'<span><b>{name}</b><small{" data-dl-ext" if attr else ""}>{small}</small></span></a>')


def os_buttons(page):
    """The download buttons. download.js points them at the newest build.
    The home card has one per system: the Mac one opens the download page, where both chips are.
    The download page has one per build."""
    if page == "home":
        links = [os_button(f"download.html?os={key}", ico, name, small, f' data-dl-build="{key}"')
                 for key, ico, name, small in BUILDS if key in ("windows", "linux")]
        links.insert(1, os_button("download.html?os=macos", "macos", "macOS",
                                  "[[dl.chips::Apple silicon or Intel::Apple silicon atau Intel]]"))
    else:
        links = [os_button(f"{REPO}/releases", ico, name, small, f' data-dl-build="{key}"')
                 for key, ico, name, small in BUILDS]
    return '        <div class="os-row">\n' + "\n".join(links) + "\n        </div>"


def home():
    feats = []
    for i, (sh, ic, k, (kie, kii), (he, hi), (pe, pi), page, (le, li)) in enumerate(FEATURES):
        feats.append(f"""    <article class="feat{' flip' if i % 2 else ''}">
      <figure class="frame">{pic(sh, "(max-width: 900px) 100vw, 660px", "f." + sh, *FEAT_ALT[sh])}</figure>
      <div class="feat-text">
        <p class="kicker">{icon(ic, 32)}<span>[[{k}.k::{kie}::{kii}]]</span></p>
        <h2>[[{k}.h::{he}::{hi}]]</h2>
        <p>[[{k}.p::{pe}::{pi}]]</p>
        <a class="more" href="{page}.html"><span>[[{k}.a::{le}::{li}]]</span>{ARROW_SVG}</a>
      </div>
    </article>""")
    nums = [("items", "i_pick_silver", count("items"), "Items", "Item"),
            ("recipes", "i_workbench", count("recipes"), "Recipes", "Resep"),
            ("blocks", "t_silver", count("tiles"), "Blocks", "Blok"),
            ("creatures", "c_boar", count("creatures"), "Creatures", "Makhluk")]
    numbers = "\n".join(f'    <a class="num" href="{p}.html">{icon(ic, 48)}<b>{n}</b><span>[[num.{p}::{e}::{i}]]</span></a>'
                        for p, ic, n, e, i in nums)
    tiles = "\n".join(
        f'    <a class="tile" href="{p}.html"><span class="slot">{icon(ic, 48)}</span><span><b>[[nav.{p}::{en}::{id_}]]</b><small>[[sub.{p}::{se}::{si}]]</small></span></a>'
        for p, ic, en, id_, se, si in NAV)
    pieces = "\n".join(f"""      <li class="piece" data-piece="audio/{f}.mp3">
        <button class="play" type="button" aria-label="{{{{music.play::Play::Putar}}}}">{PLAY_SVG}{PAUSE_SVG}</button>
        <div><h3>{name}</h3><p>[[music.{f}::{en}::{id_}]]</p>
        <input type="range" min="0" max="1000" value="0" disabled aria-label="{{{{music.seek::Place in the piece::Posisi musik}}}}"></div>
      </li>""" for f, name, en, id_ in MUSIC)
    strip = "\n".join(f"""      <figure class="shot">{pic(n, "(max-width: 700px) 82vw, 520px", "g." + n, ae, ai)}<figcaption>[[g.{n}::{ce}::{ci}]]</figcaption></figure>"""
                      for n, ae, ai, ce, ci in GALLERY)
    embers = "".join(f'<i style="--x:{x}%;--d:{d}s;--t:-{t}s;--s:{s}px"></i>'
                     for x, d, t, s in [(8, 14, 3, 3), (17, 11, 7, 2), (26, 16, 1, 3), (38, 12, 9, 2), (47, 15, 4, 3), (55, 10, 2, 2),
                                        (63, 13, 8, 3), (71, 17, 5, 2), (79, 12, 11, 3), (88, 15, 6, 2), (94, 11, 1, 3), (33, 18, 12, 2)])
    return f"""
<section class="hero">
  <div class="hero-art">
    <picture>
      <source type="image/webp" srcset="img/shots/hero-900.webp 900w, img/shots/hero-1600.webp 1600w, img/shots/hero-2400.webp 2400w" sizes="(max-width: 700px) 260vw, 112vw">
      <img src="img/shots/hero-1600.webp" width="1600" height="720" alt="{{{{alt.hero::A colony at dusk: the house and the campfire on top, miners at work in the tunnels below::Koloni saat senja: rumah dan api unggun di atas, penambang bekerja di lorong di bawahnya}}}}" fetchpriority="high">
    </picture>
  </div>
  <div class="embers" aria-hidden="true">{embers}</div>
  <div class="wrap hero-in">
    <p class="kicker">[[home.kicker::A 2D mining and colony game::Game 2D tentang menambang dan koloni]]</p>
    <h1><img class="px hero-logo" src="img/logo/logo@4x.png" alt="Cavaria" width="580" height="128"></h1>
    <p class="tagline">[[home.tag::Dig deep, build a home and lead a small crew of miners in a world without end.::Gali sedalam mungkin, bangun rumah, dan pimpin sekelompok kecil penambang di dunia tanpa ujung.]]</p>
    <div class="cta">
      <a class="btn gold big dl-main" href="{REPO}/releases" data-dl-main>{DOWN_SVG}<img class="px os" src="img/os/windows.png" alt="" width="32" height="32" hidden><span><b>Download</b><small>Coming soon</small></span></a>
      <a class="btn ghost big" href="{REPO}/releases">{TAG_SVG}<span><b>[[home.all::All releases::Semua rilis]]</b></span></a>
    </div>
    <p class="dl-chips" data-dl-chips hidden><span>[[dl.mac.which::Your Mac::Mac kamu]]</span><a href="download.html?os=mac-arm" data-dl-build="mac-arm">Apple silicon</a><a href="download.html?os=mac-intel" data-dl-build="mac-intel">Intel</a></p>
    <ul class="facts-row">
      <li>[[home.f1::Open source::Sumber terbuka]]</li>
      <li>[[home.f2::Solo or with friends::Sendiri atau bersama teman]]</li>
      <li>[[home.f3::Endless worlds from a seed::Dunia tanpa ujung dari seed]]</li>
      <li>[[home.f4::In 7 languages::Dalam 7 bahasa]]</li>
    </ul>
  </div>
  <a class="cue" href="#film" aria-label="{{{{home.down::Scroll down::Gulir ke bawah}}}}">{CHEVRON_SVG}</a>
</section>
<main id="main" class="home">
  <section class="film wrap" id="film">
    <div class="sec-head">
      <h2>[[home.film.h::One minute in Cavaria::Satu menit di Cavaria]]</h2>
      <p>[[home.film.p::Drawn by the game itself, music included.::Digambar oleh game-nya sendiri, termasuk musiknya.]]</p>
    </div>
    <div class="frame"><video controls playsinline preload="metadata" width="1280" height="720" poster="video/cavaria-film.webp" src="video/cavaria-film.mp4" aria-label="{{{{alt.film::A film of one minute: a Kin walks through the seasons, goes fishing, runs from a giant and falls deep into the mountain::Film satu menit: seorang Kin berjalan melewati musim, memancing, lari dari raksasa, lalu jatuh jauh ke dalam gunung}}}}"></video></div>
  </section>

  <section class="features wrap" id="play" aria-label="{{{{home.feats::What you do::Yang kamu lakukan}}}}">
{chr(10).join(feats)}
  </section>

  <section class="numbers" aria-label="{{{{home.nums::In the game::Di dalam game}}}}">
    <div class="wrap nums">
{numbers}
    </div>
  </section>

  <section class="wiki wrap" id="wiki">
    <div class="sec-head">
      <h2>[[home.wiki.h::The wiki::Wiki]]</h2>
      <p>[[home.wiki.p::Everything in the game, straight from its data.::Semua isi game, langsung dari datanya.]]</p>
      <button class="btn ghost" type="button" data-search>{SEARCH_SVG}<span>[[search.btn::Search::Cari]]</span><kbd>/</kbd></button>
    </div>
    <div class="tiles">
{tiles}
    </div>
  </section>

  <section class="gallery" aria-labelledby="gal-h">
    <div class="wrap sec-head">
      <h2 id="gal-h">[[home.shots.h::From the game::Dari dalam game]]</h2>
      <div class="arrows"><button class="ibtn" type="button" data-strip="-1" aria-label="{{{{g.prev::Previous::Sebelumnya}}}}">{LEFT_SVG}</button><button class="ibtn" type="button" data-strip="1" aria-label="{{{{g.next::Next::Berikutnya}}}}">{RIGHT_SVG}</button></div>
    </div>
    <div class="strip" tabindex="0" aria-label="{{{{g.label::Screenshots::Tangkapan layar}}}}">
{strip}
    </div>
  </section>

  <section class="music wrap" id="music">
    <div class="sec-head">
      <h2>[[music.h::Music::Musik]]</h2>
      <p>[[music.p::Written for Cavaria and played by the game's own code, without recordings. A piece comes with the hour and the place. Then there are only birds and wind for a while. Everyday sounds are soft: steps change with the ground, digging sounds like the rock, and nights are the quietest.::Ditulis untuk Cavaria dan dimainkan oleh kode game sendiri, tanpa rekaman. Musik datang sesuai waktu dan tempatnya. Setelah itu hanya terdengar burung dan angin untuk sementara. Suara sehari-hari terdengar lembut: bunyi langkah mengikuti tanahnya, galian terdengar sesuai batunya, dan malam adalah waktu yang paling tenang.]]</p>
    </div>
    <ul class="pieces">
{pieces}
    </ul>
  </section>

  <section class="download wrap" id="download">
    <div class="dl-card">
      <span class="dl-fire">{icon("t_hearth", 120)}</span>
      <div>
        <h2>[[dl.h::Get Cavaria::Dapatkan Cavaria]]</h2>
        <p>[[dl.p2::Free and open source. Pick your system.::Gratis dan sumber terbuka. Pilih sistemmu.]]</p>
        <p class="dl-ver"><span>[[dl.newest::Newest build::Versi terbaru]]</span> <b data-dl-version>Coming soon</b></p>
{os_buttons("home")}
        <div class="cta">
          <a class="btn ghost" href="{REPO}/releases">{TAG_SVG}<span>[[home.all::All releases::Semua rilis]]</span></a>
          <a class="btn ghost" href="{REPO}">{GITHUB_SVG}<span>[[dl.src::Source code::Kode sumber]]</span></a>
        </div>
        <p class="dl-note">[[dl.mac2::Mac: open the .dmg and drag Cavaria to Applications. The app is not signed yet, so the first time, right-click it and pick Open.::Mac: buka file .dmg lalu seret Cavaria ke Applications. Aplikasinya belum ditandatangani, jadi saat pertama, klik kanan lalu pilih Open.]]</p>
      </div>
    </div>
  </section>
</main>
<script src="js/download.js" defer></script>
<script src="js/music.js" defer></script>
"""


BENCH, AXE, PICK, FLINT, BED, FORGE = (cost(i) for i in ("workbench", "axe_wood", "pick_wood", "pick_flint", "bed", "forge"))

START_STEPS = [
    ('<kbd class="k">A</kbd><kbd class="k">D</kbd>', "move", "Bergerak", "Move",
     "A dan D untuk jalan, Spasi untuk lompat. Tahan arah ke dinding untuk memanjat.",
     "A and D to walk, Space to jump. Hold towards a wall to climb it."),
    (icon("t_trunk"), "chop", "Tebang pohon", "Fell a tree",
     "Tahan klik kiri di batang pohon. Dengan tangan kosong butuh sekitar 22 detik. Menjauh saat pohon roboh. Kayu jatuh di sepanjang batang.",
     "Hold the left mouse button on a trunk. Bare hands take about 22 seconds. Stand clear when it falls. Wood drops along the trunk."),
    (icon("i_planks"), "planks", "Buat Planks", "Make Planks",
     "Tekan C untuk membuka tas. 1 Wood jadi 2 Planks, langsung dengan tangan.",
     "Press C to open the pack. 1 Wood makes 2 Planks, by hand."),
    (icon("i_workbench"), "bench", "Pasang Workbench", "Place a Workbench",
     f"{BENCH[1]}. Pilih di hotbar, lalu klik tanah dekat api unggun. Berdiri di dekatnya untuk membuat alat.",
     f"{BENCH[0]}. Pick it on the hotbar and click the ground near the campfire. Stand close to it to make tools."),
    (icon("i_pick_wood"), "tools", "Alat pertama", "First tools",
     f"Wooden Axe: {AXE[1]}. Wooden Pick: {PICK[1]}. Tangan kosong tidak bisa menggali batu.",
     f"Wooden Axe: {AXE[0]}. Wooden Pick: {PICK[0]}. Bare hands cannot dig stone."),
    (icon("i_pick_flint"), "flint", "Flint Pick", "Flint Pick",
     f"{FLINT[1]} di Workbench. Fibre didapat dari rumput tinggi. Bijih tembaga butuh beliung ini atau yang lebih baik.",
     f"{FLINT[0]} at the Workbench. Fibre comes from tall grass. Copper ore needs this pick or better."),
    (icon("i_torch"), "torch", "Obor", "Torches",
     "1 Wood dan 1 Resin jadi 3 Torch. 1 Wood dan 1 Coal jadi 4. Pohon yang roboh kadang menjatuhkan Resin.",
     "1 Wood and 1 Resin make 3 Torches. 1 Wood and 1 Coal make 4. Felled trees sometimes drop Resin."),
    (icon("i_garb_miner"), "kin", "Beri tugas ke Kin", "Put the Kin to work",
     "Tekan K dan pilih peran untuk tiap Kin. Tekan B, lalu seret di atas tanah atau pohon untuk menandai pekerjaan.",
     "Press K and pick a role for each Kin. Press B, then drag over ground or trees to mark work."),
    (icon("t_hearth"), "hearth", "Api unggun pertama", "The first campfire",
     "Tempat koloni dimulai. Stores bisa dibuka di sini dan di tiap gudang. Tahan H untuk pulang.",
     "Where the colony began. The Stores can be reached here and in every storeroom. Hold H to go home."),
    (icon("i_bed"), "night", "Malam pertama", "The first night",
     f"Bed: {BED[1]}. Malam hari Gloamling berkeliaran di permukaan. Dimmer menyerang mulai sore Hari ke-2. Hush Tide datang malam ke-3.",
     f"Bed: {BED[0]}. At night Gloamlings roam the surface. Dimmers raid from the afternoon of Day 2. The first Hush Tide comes on night 3."),
]

START = page_head("i_workbench", "start", "Panduan", "Guide", "10 menit pertama", "The first 10 minutes",
                  "Sepuluh langkah dari tangan kosong sampai malam pertama.",
                  "Ten steps from bare hands to the first night.") + """
<main id="main" class="wrap">
  <ol class="steps">
""" + "\n".join(
    f"""    <li><div class="pic">{pic}</div><div><h3>[[step.{k}.h::{he}::{hi}]]</h3><p>[[step.{k}.p::{pe}::{pi}]]</p></div></li>"""
    for pic, k, hi, he, pi, pe in START_STEPS) + f"""
  </ol>
  <h2>[[start.next.h::After that::Setelah itu]]</h2>
  <div class="grid">
    <div class="card"><h3>{icon("i_forge")} <span>[[next1.h::Forge::Forge]]</span></h3><p>[[next1.p::{FORGE[0]} at the Workbench. Ore is smelted into bars here.::{FORGE[1]} di Workbench. Di sini bijih dilebur jadi batangan logam.]]</p></div>
    <div class="card"><h3>{icon("i_snow")} <span>[[next4.h::The first winter::Musim dingin pertama]]</span></h3><p>[[next4.p::It comes after about 18 days, and nothing grows outside then. Fill the Stores in summer and autumn. The game tells you three days ahead. Take a warm coat.::Datang setelah sekitar 18 hari, dan saat itu tidak ada yang tumbuh di luar. Isi Stores selama musim panas dan musim gugur. Game memberi tahu tiga hari sebelumnya. Siapkan mantel hangat.]]</p><p><a class="more" href="year.html"><span>[[next4.a::All about the seasons::Semua tentang musim]]</span>{ARROW_SVG}</a></p></div>
    <div class="card"><h3>{icon("t_echostone")} <span>[[next2.h::Call (Q)::Panggil (Q)]]</span></h3><p>[[next2.p::Underground, ore answers your Call and glows. Noise also wakes creatures.::Di bawah tanah, bijih menjawab panggilanmu dan bersinar. Suara juga membangunkan makhluk.]]</p></div>
    <div class="card"><h3>{icon("t_bookcase")} <span>[[next3.h::Almanac (L)::Almanac (L)]]</span></h3><p>[[next3.p::The wiki inside the game. Every recipe also shows what is missing and where to get it.::Wiki di dalam game. Tiap resep juga menunjukkan bahan yang kurang dan asalnya.]]</p></div>
  </div>
</main>
"""

CONTROLS = page_head("i_torch", "ctl", "Kontrol", "Controls", "Tombol dan mouse", "Keys and mouse",
                     "Diambil dari daftar kontrol di dalam game. Arahkan ke tombol untuk melihat fungsinya.",
                     "Taken from the game's own controls list. Point at a key to see what it does.") + """
<main id="main" class="wrap">
  <div class="card keymap" id="keymap">
    <div class="kb" id="kb" aria-hidden="true"></div>
    <div class="mouse" aria-hidden="true"><div class="l">L</div><div class="r">R</div><div class="w"></div></div>
  </div>
  <table class="keytable" id="keytable"><tbody></tbody></table>
  <h2>[[ctl.plan.h::Planning mode (B)::Mode rencana (B)]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.plan1::<kbd class="k">1</kbd> Dig. Drag over ground or trees to mark them for digging.::<kbd class="k">1</kbd> Gali. Seret di atas tanah atau pohon untuk menandai galian.]]</p></div>
    <div class="card"><p>[[ctl.plan2::<kbd class="k">2</kbd> Build. Drag to plan the block you hold.::<kbd class="k">2</kbd> Bangun. Seret untuk merencanakan blok yang kamu pegang.]]</p></div>
    <div class="card"><p>[[ctl.plan3::<kbd class="k">3</kbd> or right-drag to clear marks.::<kbd class="k">3</kbd> atau klik kanan lalu seret untuk menghapus tanda.]]</p></div>
  </div>
  <h2 id="language">[[ctl.lang.h::Language::Bahasa]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.lang1::Open Settings on the title screen or in the pause menu and click the language to change it.::Buka Pengaturan di layar judul atau menu jeda, lalu klik bahasanya untuk mengganti.]]</p></div>
    <div class="card"><p>English, Bahasa Indonesia, Русский, Español, Português (Brasil), Deutsch, Français.</p></div>
    <div class="card"><p>[[ctl.lang2::Friends can play together in different languages. Chat stays as it was written, and commands are typed in English.::Teman bisa bermain bersama dengan bahasa berbeda. Obrolan tetap seperti yang ditulis, dan perintah diketik dalam bahasa Inggris.]]</p></div>
  </div>
  <h2>[[ctl.lantern.h::The Lantern::Lantern]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.lantern1::<kbd class="k">Tab</kbd> Steer the next Kin.::<kbd class="k">Tab</kbd> Kendalikan Kin berikutnya.]]</p></div>
    <div class="card"><p>[[ctl.lantern2::<kbd class="k">Alt</kbd> + click a Kin to steer them.::<kbd class="k">Alt</kbd> + klik pada Kin untuk mengendalikannya.]]</p></div>
  </div>
  <h2>[[ctl.fish.h::A fish on the line::Saat ikan menyambar]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.fish1::Hold the left mouse button to reel. Let go before the line turns red.::Tahan klik kiri untuk menggulung senar. Lepaskan sebelum senarnya memerah.]]</p></div>
    <div class="card"><p>[[ctl.fish2::<kbd class="k">A</kbd> <kbd class="k">D</kbd> Lean the rod against the way the fish runs.::<kbd class="k">A</kbd> <kbd class="k">D</kbd> Condongkan joran melawan arah lari ikan.]]</p></div>
    <div class="card"><p>[[ctl.fish3::On the ice, hold the right mouse button to widen the hole for a big fish. When the hole freezes over, click to break it.::Di atas es, tahan klik kanan untuk melebarkan lubang bagi ikan besar. Saat lubangnya membeku, klik untuk memecahnya.]]</p></div>
  </div>
  <p class="dim" style="margin-top:14px">[[ctl.pause::Panels pause the world. Planning does not.::Panel menghentikan waktu. Mode rencana tidak.]]</p>
</main>
<script src="js/pages.js" defer></script>
"""


# Indonesian for each command of commands.json. The words, forms and examples come from the file, so
# a new command shows up by itself and fails the build until it has its Indonesian line here.
COMMAND_ID = {
    "help": "Menampilkan daftar perintah, atau penjelasan salah satunya.",
    "who": "Menampilkan siapa saja yang main dan di mana mereka.",
    "tell": "Mengirim pesan ke satu pemain saja.",
    "where": "Menampilkan posisimu, hari ke berapa dan seed dunia.",
    "mute": "Menyembunyikan pesan seorang pemain, atau memunculkannya lagi.",
    "rally": "Memanggil semua Kin pulang, atau menyuruh mereka kembali bekerja.",
    "come": "Meminta seorang Kin mengikutimu, atau berhenti.",
    "job": "Memberi tugas kepada seorang Kin.",
    "make": "Membuat barang sendiri, atau memesannya ke para Kin.",
    "give": "Memasukkan barang ke dalam tas.",
    "time": "Memajukan hari ke jam tertentu.",
    "season": "Memindahkan tahun ke musim tertentu.",
    "weather": "Mengganti cuaca.",
    "go": "Memindahkanmu ke suatu tempat, atau ke dekat seorang pemain.",
    "heal": "Menyembuhkanmu atau seorang pemain.",
    "kin": "Mendatangkan Kin baru.",
    "spawn": "Memunculkan makhluk di dekatmu.",
    "calm": "Mengakhiri serangan atau perkelahian di sekitar.",
    "kick": "Mengeluarkan seorang pemain.",
    "keeper": "Memberi seorang pemain semua perintah, atau mencabutnya lagi.",
    "say": "Mengumumkan sesuatu ke semua orang.",
    "save": "Menyimpan dunia sekarang juga.",
    "stop": "Menyimpan lalu mematikan server.",
}


def commands():
    rows = data("commands")
    out = []
    for who, ic, he, hi, pe, pi in [
        ("everybody", "i_torch", "For everybody", "Untuk semua pemain", "Anyone who plays may use these.", "Bisa dipakai siapa saja yang sedang main."),
        ("keeper", "i_key_deep", "For keepers", "Untuk keeper", "Whoever keeps the world. Playing alone, that is you. On a server it is whom the owner named.", "Untuk yang mengurus dunia. Kalau main sendiri, itu kamu. Di server, pemain yang ditunjuk pemiliknya."),
        ("server", "i_forge", "In the server window", "Di jendela server", "Typed by the owner where the server runs. Every command works there without its slash.", "Diketik pemilik di tempat server berjalan. Di sana semua perintah bisa dipakai tanpa garis miring."),
    ]:
        mine = [c for c in rows if c["who"] == who]
        body = "".join(
            f"""<tr id="cmd-{c["word"]}"><td><b><code>{"" if who == "server" else "/"}{c["word"]}</code></b>"""
            + (f"""<br><small class="dim">{", ".join(c["also"])}</small>""" if c["also"] else "")
            + f"""</td><td><span>[[cmd.{c["word"]}::{c["help"]}::{COMMAND_ID[c["word"]]}]]</span><br><code>{c["usage"]}</code></td><td><code>{c["example"]}</code></td></tr>"""
            for c in mine)
        out.append(f"""  <h2 id="{who}">{icon(ic)} <span>[[chat.{who}.h::{he}::{hi}]]</span></h2>
  <p class="dim">[[chat.{who}.p::{pe}::{pi}]]</p>
  <div class="card scroll"><table class="plain cmds"><thead><tr><th>[[chat.th.word::Command::Perintah]]</th><th>[[chat.th.does::What it does::Fungsinya]]</th><th>[[chat.th.say::Example::Contoh]]</th></tr></thead><tbody>{body}</tbody></table></div>""")
    assert sum(c["who"] in ("everybody", "keeper", "server") for c in rows) == len(rows)
    return "\n".join(out)


CHAT = page_head("i_horn_bone", "chat", "Chat dan perintah", "Chat and commands", "Ngobrol dan perintah", "Talk and commands",
                 "Satu baris untuk dua hal: kata-kata untuk semua orang, atau perintah yang diawali garis miring.",
                 "One line for both: words for everybody, or a command that starts with a slash.") + f"""
<main id="main" class="wrap">
  <div class="grid two">
    {shot("chat", ("The line", "Baris chat"), ("The chat line open in the game with what fits above it", "Baris chat terbuka di dalam game dengan saran di atasnya"), sizes="(max-width: 760px) 100vw, 580px")}
    <div class="card">
      <h3><kbd class="k">Enter</kbd> <span>[[chat.enter.h::Talk::Ngobrol]]</span></h3><p>[[chat.enter.p::Enter opens a line. Everybody who plays in this world reads what you write, and the Kin close by hear it.::Enter membuka baris chat. Semua yang main di dunia ini membaca tulisanmu, dan Kin di dekatmu ikut mendengar.]]</p>
      <h3><kbd class="k">/</kbd> <span>[[chat.slash.h::Command::Perintah]]</span></h3><p>[[chat.slash.p::First the word, then what, how many and who. Leave out how many and it is 1, leave out who and it is you.::Tulis kata perintahnya, lalu apa, berapa, dan siapa. Kalau jumlahnya tidak ditulis berarti 1, kalau nama tidak ditulis berarti kamu.]]</p>
      <h3><kbd class="k">Tab</kbd> <span>[[chat.tab.h::Help while you type::Bantuan saat mengetik]]</span></h3><p>[[chat.tab.p::The game shows what fits, and Tab takes it. The start of a name is enough while only one thing fits. Arrow up brings back what you sent.::Game menampilkan pilihan yang cocok, dan Tab mengambilnya. Awal nama sudah cukup selama hanya satu yang cocok. Panah atas memunculkan lagi yang sudah kamu kirim.]]</p>
    </div>
  </div>
""" + commands() + f"""
  <h2 id="good">[[chat.good.h::Good to know::Perlu diketahui]]</h2>
  <div class="grid">
""" + """    <div class="card"><h3>[[chat.g1.h::No harm done::Tidak merusak]]</h3><p>[[chat.g1.p::Each command does one thing. Time only moves on, and no command opens a seal or goes past a closed one.::Tiap perintah hanya melakukan satu hal. Waktu cuma bisa maju, dan tidak ada perintah yang membuka segel atau melewati segel yang tertutup.]]</p></div>
    <div class="card"><h3>[[chat.g2.h::A mistake::Kalau salah ketik]]</h3><p>[[chat.g2.p::The answer names the nearest right word and nothing changes.::Jawabannya menyebut kata yang paling mirip, dan tidak ada yang berubah.]]</p></div>
    <div class="card"><h3>[[chat.g3.h::The Kin answer::Kin menjawab]]</h3><p>[[chat.g3.p::Say hello, good night or thanks near them. Call one by name and they come closer.::Ucapkan hello, good night atau thanks di dekat mereka. Panggil namanya, dan ia akan mendekat.]]</p></div>
    <div class="card"><h3>[[chat.g4.h::Keepers on a server::Keeper di server]]</h3><p>[[chat.g4.p::The owner names them with keeper in the server window, or with --keepers when it starts.::Pemilik menunjuk mereka lewat perintah keeper di jendela server, atau dengan --keepers saat menjalankannya.]]</p></div>
  </div>
</main>
"""

def catalog(page, ic, key, eb_id, eb_en, h_id, h_en, lead_id, lead_en):
    return page_head(ic, key, eb_id, eb_en, h_id, h_en, lead_id, lead_en) + f"""
<main id="main" class="wrap" data-catalog="{page}">
  <div class="filters"><div class="row">
    <label class="field">{SEARCH_SVG}<input type="search" id="q" autocomplete="off" spellcheck="false" aria-label="{{{{cat.filter.l::Filter this list::Saring daftar ini}}}}" placeholder="{{{{cat.filter::Filter by name or material::Saring nama atau bahan}}}}"></label>
    <div class="chips" id="chips" role="group" aria-label="{{{{cat.groups::Groups::Kelompok}}}}"></div>
  </div></div>
  <p class="count" id="count" aria-live="polite"></p>
  <div class="cards" id="cards"></div>
</main>
<dialog id="sheet" aria-labelledby="sheet-title"><div class="sheet" id="sheet-body"></div></dialog>
<script src="js/catalog.js" defer></script>
"""


ITEMS = catalog("items", "i_pick_copper", "items", "Wiki", "Wiki", "Item", "Items",
                "Semua item di game, dengan cara mendapatkan dan kegunaannya. Klik kartu untuk detail.",
                "Every item in the game, with how to get it and what it is for. Click a card for details.")
BLOCKS = catalog("blocks", "t_copper", "blocks", "Wiki", "Wiki", "Blok", "Blocks",
                 "Tanah, batu, bijih, tanaman dan benda yang bisa kamu temui. Waktu gali dihitung untuk alat dengan power 1.",
                 "Ground, stone, ore, plants and objects you can meet. Dig times are for a tool of power 1.")
CREATURES = catalog("creatures", "c_woolback", "mobs", "Wiki", "Wiki", "Makhluk", "Creatures",
                    "Hewan, pencuri, bayangan dan monster besar. Di mana mereka hidup dan apa yang mereka jatuhkan.",
                    "Animals, thieves, shades and great beasts. Where they live and what they drop.")
RECIPES = catalog("recipes", "i_workbench", "recipes", "Wiki", "Wiki", "Resep", "Recipes",
                  "Semua resep, dikelompokkan per stasiun. Cari dengan nama hasil atau bahan.",
                  "Every recipe, grouped by station. Search by result or by material.")

def stock_crew():
    return int(float(re.search(r"crew:\s*([\d.]+)", rules("kin"))[1]))


def stock_chips():
    """What the colony keeps in its Stores, from kin.ron."""
    block = re.search(r"stock: \[(.*?)\]", rules("kin"), re.S)[1]
    return "".join(f'<a class="mini" href="items.html#{i}"><img class="px" src="img/icons/i_{i}.png" alt="" width="22" height="22" loading="lazy">{n} {NAME[i]}</a>'
                   for i, n in re.findall(r'\("(\w+)", (\d+)\)', block))


COLONY = page_head("i_garb_miner", "colony", "Koloni", "Colony", "Mengurus koloni", "Run a colony",
                   "Kin adalah orang-orangmu. Mereka menggali, membangun, bertani, memasak dan bertarung.",
                   "The Kin are your people. They dig, build, farm, cook and fight.") + """
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{toc::On this page::Di halaman ini}}">
    <a href="#lantern">Lantern</a><a href="#roles">[[toc.roles::Roles and jobs::Peran dan tugas]]</a><a href="#orders">[[toc.orders::Orders::Perintah]]</a><a href="#people">[[toc.people::Newcomers::Anggota baru]]</a><a href="#danger">[[toc.danger::Raids::Serangan]]</a><a href="#clans">[[toc.clans::Other clans::Klan lain]]</a><a href="#homes">[[toc.homes::Homes and renown::Rumah dan renown]]</a>
  </nav>

  <h2 id="lantern">Lantern</h2>
  <div class="grid two">
    <div class="card">
      <p>[[lan.p1::You steer one Kin: the Lantern-bearer. A small lantern at the hip marks who you are steering.::Kamu mengendalikan satu Kin: pembawa Lantern. Lentera kecil di pinggangnya menandai siapa yang sedang kamu kendalikan.]]</p>
      <ul class="facts">
        <li><kbd class="k">Tab</kbd><span>[[lan.tab::Pass to the next Kin.::Pindah ke Kin berikutnya.]]</span></li>
        <li><kbd class="k">Alt</kbd><span>[[lan.alt::Alt + click a Kin to steer them.::Alt + klik pada Kin untuk mengendalikannya.]]</span></li>
        <li><kbd class="k">K</kbd><span>[[lan.k::Or use the button in the Kin panel.::Atau pakai tombol di panel Kin.]]</span></li>
      </ul>
    </div>
    <div class="card">
      <ul class="facts">
        <li>ICON_PACK<span>[[lan.f1::The pack moves with the Lantern.::Isi tas ikut pindah bersama Lantern.]]</span></li>
        <li>ICON_PICK<span>[[lan.f2::The Kin you leave goes straight back to work.::Kin yang kamu tinggalkan langsung kembali ke tugasnya.]]</span></li>
        <li>ICON_FOOD<span>[[lan.f3::The bearer still gets hungry and tired, but more slowly.::Pembawa Lantern tetap lapar dan lelah, tapi lebih lambat.]]</span></li>
        <li>ICON_GRAVE<span>[[lan.f4::If the bearer falls, the Lantern passes to the nearest living Kin.::Jika pembawa Lantern gugur, Lantern pindah ke Kin terdekat yang masih hidup.]]</span></li>
      </ul>
    </div>
  </div>

  <h2 id="roles">[[roles.h::Roles and jobs::Peran dan tugas]]</h2>
  <p class="dim">[[roles.p::In the Kin panel (K), each Kin has five job cells. Click to cycle the priority: off, low, normal, high. A role sets them all at once.::Di panel Kin (K), tiap Kin punya lima kotak tugas. Klik untuk mengganti prioritas: mati, rendah, normal, tinggi. Peran mengatur semuanya sekaligus.]]</p>
  <div class="card scroll"><table class="plain" id="roles-table"></table></div>
  <div class="grid jobs" id="jobs" style="margin-top:14px"></div>

  <h2 id="orders">[[orders.h::Orders::Perintah]]</h2>
  <div class="grid">
    <div class="card"><h3>[[o1.h::Mark work::Tandai pekerjaan]]</h3><p>[[o1.p::Press B and drag. Kin with the Dig or Build job do it, using materials from the Stores.::Tekan B dan seret. Kin dengan tugas Dig atau Build yang mengerjakannya, memakai bahan dari Stores.]]</p></div>
    <div class="card"><h3>[[o2.h::Hand out gear::Bagikan perlengkapan]]</h3><p>[[o2.p::Each Kin can hold a tool, a weapon and garb. Hold the thing and press Give in the Kin panel.::Tiap Kin bisa memegang alat, senjata dan pakaian. Pegang barangnya lalu tekan Give di panel Kin.]]</p></div>
    <div class="card"><h3>[[o3.h::Follow and Rally::Ikuti dan Rally]]</h3><p>[[o3.p::Up to three Kin can follow you. Rally calls everyone home.::Sampai tiga Kin bisa mengikutimu. Rally memanggil semua Kin pulang.]]</p></div>
    <div class="card"><h3>[[o4.h::Why someone is idle::Alasan menganggur]]</h3><p>[[o4.p::The Kin panel always shows what each Kin is doing, and why someone is idle.::Panel Kin selalu menunjukkan apa yang sedang dikerjakan tiap Kin, dan kenapa ada yang diam.]]</p></div>
    <div class="card"><h3>[[o5.h::Rooms of their own::Ruangan buatan sendiri]]</h3><p>[[o5.p::When beds are missing, the Kin build or dig simple rooms near home, then a storeroom. Workbench, Forge, Kitchen and Loom are yours to build. Their own plans show as small grey dots. Clear one and they stop.::Saat tempat tidur kurang, Kin membangun atau menggali ruangan sederhana di dekat rumah, lalu gudang. Workbench, Forge, Kitchen dan Loom kamu yang membangun. Rencana mereka tampil sebagai titik abu-abu kecil. Hapus satu dan mereka berhenti.]]</p></div>
    <div class="card"><h3>[[o6.h::Expeditions::Ekspedisi]]</h3><p>[[o6.p::With five Kin and enough food and torches, two or three go out on a quiet morning and bring back ore and news. They never pass a closed seal. Rally calls them home.::Dengan lima Kin serta makanan dan obor yang cukup, dua atau tiga orang berangkat di pagi yang tenang dan pulang membawa bijih dan kabar. Mereka tidak pernah melewati segel yang tertutup. Rally memanggil mereka pulang.]]</p></div>
    <div class="card"><h3>[[o7.h::You decide::Kamu yang menentukan]]</h3><p>[[o7.p::Your marks and orders always come first. In the Colony panel (T), under Plans, you can switch building and expeditions off.::Tanda dan perintahmu selalu didahulukan. Di panel Koloni (T), bagian Plans, kamu bisa mematikan pembangunan dan ekspedisi.]]</p></div>
  </div>

  <h2 id="stocks">[[stocks.h::Stocks::Persediaan]]</h2>
  <p class="dim">[[stocks.p::The colony knows how much of each thing it wants in the Stores. Free hands fill what is short, and the Colony panel names it.::Koloni tahu berapa banyak tiap barang yang perlu ada di Stores. Kin yang sedang senggang mengisi yang kurang, dan panel Koloni menyebutkannya.]]</p>
  <div class="card"><h3>[[stocks.a.h::Wanted for a crew of STOCK_CREW::Kebutuhan untuk STOCK_CREW Kin]]</h3><p>STOCK_CHIPS</p>
    <p class="dim">[[stocks.a.p::A crew twice as big wants half as much again. An ore counts once someone has the pick for it, arrows once someone shoots, and twice as many on the day of a raid.::Kalau anggotanya dua kali lipat, kebutuhannya naik setengahnya. Bijih baru dihitung setelah ada yang punya pickaxe yang cocok, anak panah setelah ada yang memanah, dan jumlahnya dobel di hari serangan.]]</p></div>
  <div class="grid two" style="margin-top:12px">
    <div class="card"><h3>ICON_STEW <span>[[stocks.b.h::Food counts in days::Makanan dihitung per hari]]</span></h3><p>[[stocks.b.p::Under 6 days of food it comes before everything, under 12 days before building and digging.::Kalau makanan tinggal kurang dari 6 hari, itu didahulukan. Kurang dari 12 hari, didahulukan dari membangun dan menggali.]]</p></div>
    <div class="card"><h3>ICON_SNOW <span>[[stocks.c.h::Before winter::Menjelang musim dingin]]</span></h3><p>[[stocks.c.p::Every day ahead on which nothing grows adds a day of food, and some more wood, coal and torches.::Setiap hari ke depan tanpa panen menambah kebutuhan makanan satu hari, plus sedikit kayu, batu bara dan obor.]]</p></div>
  </div>

  <h2 id="people">[[people.h::Newcomers and needs::Anggota baru dan kebutuhan]]</h2>
  <div class="grid two">
    <div class="card"><h3>[[people.new.h::Newcomers::Anggota baru]]</h3><ul class="facts">
      <li>ICON_SEAL<span>[[people.n1::Each level of renown brings someone new.::Tiap level renown membawa satu orang baru.]]</span></li>
      <li>ICON_BED<span>[[people.n2::They only come when a bed in a room is free.::Mereka hanya datang jika ada tempat tidur kosong di dalam ruangan.]]</span></li>
      <li>ICON_SILK<span>[[people.n3::Silk cocoons underground hold people. Press E to cut them free.::Kepompong sutra di bawah tanah berisi orang. Tekan E untuk membebaskannya.]]</span></li>
    </ul></div>
    <div class="card"><h3>[[people.needs.h::Needs::Kebutuhan]]</h3><p>[[people.needs.p::Each Kin has a name, two traits, skills that grow, hunger, rest, spirits, friends and memories. They need food, a bed in a room and light.::Tiap Kin punya nama, dua sifat, keahlian yang tumbuh, rasa lapar, lelah, semangat, teman dan ingatan. Mereka butuh makanan, tempat tidur di dalam ruangan dan cahaya.]]</p><p class="dim"><span>[[people.skills::Skills::Keahlian]]</span>: <span id="skills"></span></p><p><a class="more" href="kin.html"><span>[[people.more::The life of the Kin::Kehidupan para Kin]]</span>ARROW</a></p></div>
  </div>

  <h2 id="danger">[[danger.h::Raids::Serangan]]</h2>
  <div class="grid two">
    <div class="card"><h3>ICON_DIMMER <span>[[raid.h::Dimmer raids::Serangan Dimmer]]</span></h3><ul>
      <li>[[raid.1::First on the afternoon of Day 2, then about every 3 days. Never on a Hush night or in a storm.::Pertama kali sore Hari ke-2, lalu sekitar tiap 3 hari. Tidak pernah di malam Hush atau saat badai.]]</li>
      <li>[[raid.2::They go for a storeroom or a home near the surface, take up to a quarter of a pile and flee. A raid lasts about two minutes.::Mereka menuju gudang atau rumah dekat permukaan, mengambil sampai seperempat tumpukan, lalu kabur. Satu serangan sekitar dua menit.]]</li>
      <li>[[raid.3::Kill a thief before it escapes to win back what it carried.::Bunuh pencuri sebelum kabur untuk mendapatkan barangmu lagi.]]</li>
      <li>[[raid.4::Madam Snuff leads every third raid from the fourth on.::Madam Snuff memimpin tiap serangan ketiga, mulai dari serangan keempat.]]</li>
      <li>[[raid.5::Emptying Dimmer Warrens makes raids smaller.::Mengosongkan Dimmer Warren membuat serangan lebih kecil.]]</li>
    </ul></div>
    <div class="card"><h3>ICON_HUSH <span>[[tide.h::Hush Tides::Hush Tide]]</span></h3><ul>
      <li>[[tide.1::First on night 3, then every 4 nights. A gong warns you at dusk.::Pertama di malam ke-3, lalu tiap 4 malam. Gong berbunyi saat senja sebagai tanda.]]</li>
      <li>[[tide.2::Hushlings and Mufflers come for the first campfire and anyone in the dark.::Hushling dan Muffler datang ke api unggun pertama dan ke siapa saja yang ada di gelap.]]</li>
      <li>[[tide.3::The Hush drains colour and dazes whoever it touches.::Hush menyedot warna dan membuat linglung siapa saja yang disentuhnya.]]</li>
      <li>[[tide.4::Stay home with light, walls and company. Hold until dawn.::Tetap di rumah dengan cahaya, dinding dan teman. Bertahan sampai fajar.]]</li>
    </ul></div>
  </div>
  <div class="grid two beside" style="margin-top:12px">
  SHOT_RAID
  <div class="card"><h3>[[def.h::Defences::Pertahanan]]</h3>
    <ul class="facts">
      <li>ICON_TURRET<span>[[def.1::Bolt Posts shoot raiders and beasts by themselves, using arrows from the Stores.::Bolt Post menembak perampok dan monster sendiri, memakai panah dari Stores.]]</span></li>
      <li>ICON_THORNS<span>[[def.2::Spike Traps hurt whatever walks over them.::Spike Trap melukai apa saja yang lewat di atasnya.]]</span></li>
      <li>ICON_BULWARK<span>[[def.3::Bulwark blocks take raiders a long time to break. Doors hold them a while.::Blok Bulwark lama dihancurkan perampok. Pintu menahan mereka sebentar.]]</span></li>
      <li>ICON_HEARTHS<span>[[def.4::The first campfire burns raiders that come close, harder for each Kin standing by it.::Api unggun pertama membakar perampok yang mendekat, makin kuat untuk tiap Kin yang berdiri di dekatnya.]]</span></li>
      <li>ICON_BOW<span>[[def.5::Give Guards a bow or a blade. They work near home and stand in front when danger comes.::Beri Guard busur atau pedang. Mereka bekerja dekat rumah dan berdiri di depan saat bahaya datang.]]</span></li>
    </ul>
  </div>
  </div>

  <h2 id="clans">[[clans.h::Other clans::Klan lain]]</h2>
  <div class="grid two beside">
    SHOT_HOLD
    <div class="card">
      <h3>[[clans.a.h::Holds::Hold]]</h3><p>[[clans.a.p::Walk far along the surface, east or west, and you come to the villages of other clans.::Berjalanlah jauh di permukaan, ke timur atau barat, dan kamu akan sampai di desa klan lain.]]</p>
      <h3>[[clans.b.h::Barter::Barter]]</h3><p>[[clans.b.p::They trade by tally, never with money. Each clan makes things of its own.::Mereka barter dengan sistem tally, tanpa uang. Tiap klan membuat barangnya sendiri.]]</p>
      <h3>[[clans.c.h::Trust::Kepercayaan]]</h3><p>[[clans.c.p::A Stranger becomes Known, then a Friend, then an Ally. Allies fight beside you in raids.::Dari Stranger kamu jadi Known, lalu Friend, lalu Ally. Ally ikut bertarung saat ada serangan.]]</p>
    </div>
  </div>
  <div class="grid jobs" id="clans-list" style="margin-top:12px"></div>

  <h2 id="homes">[[homes.h::Homes and renown::Rumah dan renown]]</h2>
  <div class="grid two beside">
    SHOT_HOME
    <div class="card"><h3>[[homes.rooms.h::Rooms anywhere::Ruangan di mana saja]]</h3><p>[[homes.p1::Close in a space with walls, floor and roof, give it a door, ladder or platform and a light, and it becomes a room. It works on the hill or deep underground.::Tutup sebuah ruang dengan dinding, lantai dan atap, beri pintu, tangga atau platform dan cahaya, maka jadilah ruangan. Bisa di bukit atau jauh di bawah tanah.]]</p>
    <p>[[homes.p2::Furniture names the room: a bed makes a Bedroom, a Store Chest a Storeroom, a Workbench a Workshop. Bigger, brighter and nicer rooms help more. Press B to see them.::Perabot menentukan jenis ruangan: tempat tidur jadi Kamar, Store Chest jadi Gudang, Workbench jadi Bengkel. Ruangan yang lebih besar, terang dan bagus lebih membantu. Tekan B untuk melihatnya.]]</p>
    <p>[[homes.p3::Each Kin makes a bed in a room their home. They put things away and eat at the nearest storeroom, so Kin who live deep work deep.::Tiap Kin menjadikan tempat tidur di ruangan sebagai rumahnya. Mereka menyimpan barang dan makan di gudang terdekat, jadi Kin yang tinggal di dalam bekerja di dalam.]]</p></div>
  </div>
  <div class="grid two" style="margin-top:12px">
    <div class="card"><h3>[[homes.renown.h::Renown and seals::Renown dan segel]]</h3><p>[[homes.p4::Goals bring renown. Each level brings a newcomer, room for one more Kin and a choice of three perks. Press T for the Colony panel.::Tujuan memberi renown. Tiap level membawa satu pendatang baru, tempat untuk satu Kin lagi dan pilihan tiga perk. Tekan T untuk panel Koloni.]]</p>
    <p>[[homes.p5::Each layer is shut by a seal. Make its key at the Forge, set it in the shrine and hold the shrine while the Hush and the layer's Warden come. Kin who walk with you clear the Hush off the shrine and fight the Warden at arm's length. Then the seal breaks and the layer below opens. Under the last one lies the Below, which never ends.::Tiap lapisan ditutup segel. Buat kuncinya di Forge, pasang di kuil, lalu jaga kuil saat Hush dan Warden lapisan itu datang. Kin yang mengikutimu mengusir Hush dari kuil dan melawan Warden dari jarak aman. Setelah itu segel pecah dan lapisan di bawahnya terbuka. Di bawah yang terakhir ada the Below, yang tidak pernah berakhir.]]</p>
    <p>[[homes.p6::A perk taken again goes up a rank. Goals and levels never run out. When the colony is as big as it can be, a level brings goods instead.::Perk yang diambil lagi naik satu tingkat. Tujuan dan level tidak pernah habis. Saat koloni sudah sebesar mungkin, level membawa barang.]]</p></div>
  </div>
</main>
<script src="js/pages.js" defer></script>
"""
for k, v in {
    "ICON_PACK": icon("i_barrel"), "ICON_PICK": icon("i_pick_copper"), "ICON_FOOD": icon("i_bread"),
    "ICON_GRAVE": icon("t_grave"), "ICON_BED": icon("i_bed"), "ICON_BREAD": icon("i_stew"), "ICON_SILK": icon("i_silk"),
    "STOCK_CREW": str(stock_crew()), "STOCK_CHIPS": stock_chips(), "ICON_STEW": icon("i_stew"), "ICON_SNOW": icon("i_snow"),
    "ICON_SEAL": icon("t_seal_shrine"), "ICON_DIMMER": icon("c_dimmer"), "ICON_HUSH": icon("c_hushling"),
    "ICON_TURRET": icon("i_turret"), "ICON_THORNS": icon("i_thorns"), "ICON_BULWARK": icon("i_bulwark"),
    "ICON_HEARTHS": icon("t_hearth"), "ICON_BOW": icon("i_bow_wood"), "ARROW": ARROW_SVG,
    "SHOT_RAID": shot("raid", ("A raid at night", "Serangan di malam hari"), FEAT_ALT["raid"], sizes="(max-width: 760px) 100vw, 580px"),
    "SHOT_HOLD": shot("hold", ("A Hold on the heath", "Hold di padang heath"), ("Guests in the village of another clan: a brick house, a long table and people in green hoods", "Tamu di desa klan lain: rumah bata, meja panjang dan orang-orang bertudung hijau"), sizes="(max-width: 760px) 100vw, 580px"),
    "SHOT_HOME": shot("home", ("A house with a room for everything", "Rumah dengan ruangan untuk segalanya"), ("A two-storey house cut open: a kitchen, a workshop and beds, lamps in every room", "Rumah dua lantai yang terlihat isinya: dapur, bengkel dan tempat tidur, dengan lampu di tiap ruangan"), sizes="(max-width: 760px) 100vw, 580px"),
}.items():
    COLONY = COLONY.replace(k, v)

ASKS = [
    # icon, key, what they want
    ("i_rope", "thing", ("Things", "Barang"), ("Some rope, torches or a quartz. It is a surprise.", "Tali, obor atau kuarsa. Untuk apa, itu rahasia.")),
    ("i_pie", "food", ("Food", "Makanan"), ("The pie they dreamed of last night.", "Pie yang semalam mereka impikan.")),
    ("i_bed", "bed", ("A bed", "Tempat tidur"), ("A place of their own, off the cold ground.", "Tempat tidur sendiri, bukan tanah yang dingin.")),
    ("t_trunk", "walk", ("A walk", "Jalan-jalan"), ("A stroll with you, or a race.", "Jalan santai bersamamu, atau balapan.")),
    ("i_chatterpot", "dare", ("A dare", "Tantangan"), ("They bet that you will not swim, shout or dig where they say.", "Mereka bertaruh kamu tidak berani berenang, berteriak atau menggali di tempat yang mereka tunjuk.")),
    ("i_tea", "remedy", ("Help", "Bantuan"), ("Something warm for a friend who is ill.", "Sesuatu yang hangat untuk teman yang sakit.")),
    ("i_bread", "settle", ("Peace", "Damai"), ("Two of them are not speaking. Could you?", "Dua teman tidak saling bicara. Bisakah kamu membantu?")),
    ("i_silk", "trapped", ("A rescue", "Penyelamatan"), ("Someone is stuck underground. They heard the knocking.", "Ada yang terjebak di bawah tanah. Mereka mendengar ketukannya.")),
]
# Indonesian for each ailment of ails.ron: name, cause and signs, what helps. A new one fails the build.
AILS = {
    "shivers": ("Menggigil", ("Cold and wet. They shiver, sneeze and rub their arms.", "Kedinginan dan basah. Menggigil, bersin dan menggosok lengan."), ("A warm room, a bed and something hot.", "Ruangan hangat, tempat tidur dan yang panas-panas.")),
    "belly": ("Sakit perut", ("Doubtful food. They hold their belly and slump.", "Salah makan. Memegangi perut dan lemas."), ("It passes. Tea or bread settles it.", "Nanti sembuh sendiri. Teh atau roti membantu.")),
    "spores": ("Batuk spora", ("Too long in the glowing woods. They cough and hold their chest.", "Menghirup terlalu banyak di hutan bercahaya. Batuk dan memegangi dada."), ("Clean air, rest and tea.", "Udara bersih, istirahat dan teh.")),
    "wound": ("Demam luka", ("A wound left alone. They limp and hold their arm.", "Luka yang dibiarkan. Pincang dan memegangi lengan."), ("A clean dressing and bed.", "Balutan bersih dan istirahat di tempat tidur.")),
    "quiet": ("Kebisuan", ("The Hush brushed past. They stare and say little.", "Tersentuh Hush. Menatap kosong dan jarang bicara."), ("Firelight and company.", "Cahaya api dan teman.")),
    "worn": ("Kelelahan", ("No sleep for too long. They rub their eyes and yawn.", "Terlalu lama tidak tidur. Mengucek mata dan menguap."), ("Sleep.", "Tidur.")),
}


def ailments():
    cards = []
    for name, label, cure in re.findall(r'\(name: "(\w+)", label: "([^"]+)".*?cure: \[([^\]]*)\]', rules("ails"), re.S):
        title, (ce, ci), (he, hi) = AILS[name]
        things = "".join(f'<a class="mini" href="items.html#{i}"><img class="px" src="img/icons/i_{i}.png" alt="" width="22" height="22" loading="lazy">{NAME[i]}</a>' for i in re.findall(r'"(\w+)"', cure))
        cards.append(f"""    <div class="card"><h3>[[ill.{name}.h::{label}::{title}]]</h3><p>[[ill.{name}.p::{ce}::{ci}]]</p><p class="dim">[[ill.{name}.c::{he}::{hi}]]</p><p>{things}</p></div>""")
    assert len(cards) == len(AILS)
    return "\n".join(cards)


KIN = page_head("i_tea", "kin", "Kin", "Kin", "Kehidupan para Kin", "The life of the Kin",
                "Tiap Kin punya cerita sendiri. Inilah yang terjadi di sela pekerjaan mereka.",
                "Every Kin is someone. This is what happens between their jobs.") + f"""
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{{{toc::On this page::Di halaman ini}}}}">
    <a href="#moods">[[toc.moods::Bodies and moods::Tubuh dan suasana hati]]</a><a href="#friends">[[toc.friends::Friends and quarrels::Teman dan pertengkaran]]</a><a href="#asks">[[toc.asks::Requests::Permintaan]]</a><a href="#own">[[toc.own::On their own::Inisiatif sendiri]]</a><a href="#ill">[[toc.ill::Illness::Sakit]]</a><a href="#goodbye">[[toc.goodbye::Saying goodbye::Perpisahan]]</a>
  </nav>

  <h2 id="moods">[[moods.h::Bodies and moods::Tubuh dan suasana hati]]</h2>
  <div class="grid two beside">
    {shot("fireside", ("Evening by the fire", "Malam di dekat api"), FEAT_ALT["fireside"], sizes="(max-width: 760px) 100vw, 580px")}
    <div class="card">
      <h3>[[life.body.h::Bodies::Tubuh]]</h3><p>[[life.body.p::Each Kin has their own strength, stamina and health, and it shows in their build. Use trains them. Tired Kin slow down, yawn and stumble until they sleep.::Tiap Kin punya kekuatan, stamina dan kesehatan sendiri, dan itu terlihat dari tubuhnya. Semuanya terlatih jika dipakai. Kin yang lelah melambat, menguap dan tersandung sampai mereka tidur.]]</p>
      <h3>[[life.mood.h::Moods::Suasana hati]]</h3><p>[[life.mood.p::You can see how they feel. They laugh, clap and dance, or they shiver, sulk and hang their heads. Good food, a nice room and friends lift their spirits.::Perasaan mereka terlihat. Mereka tertawa, bertepuk tangan dan menari, atau menggigil, merajuk dan menunduk. Makanan enak, kamar yang bagus dan teman membuat mereka semangat lagi.]]</p>
      <h3>[[life.fun.h::Nonsense::Tingkah iseng]]</h3><p>[[life.fun.p::There is always time for it. They chase a hat in the wind, try out an echo, throw snowballs, arm-wrestle and dance before supper.::Selalu ada waktu untuk iseng. Mereka mengejar topi yang terbang, mencoba gema, perang bola salju, adu panco dan menari sebelum makan malam.]]</p>
    </div>
  </div>

  <h2 id="friends">[[friends.h::Friends and quarrels::Teman dan pertengkaran]]</h2>
  <div class="grid">
    <div class="card"><h3>[[friends.a.h::Kindness::Kebaikan]]</h3><p>[[friends.a.p::They share food with the hungry, lay a blanket over the tired, cheer up the sad and sit with the ill.::Mereka berbagi makanan dengan yang lapar, menyelimuti yang lelah, menghibur yang sedih dan menemani yang sakit.]]</p></div>
    <div class="card"><h3>[[friends.b.h::Quarrels::Pertengkaran]]</h3><p>[[friends.b.p::They remember kindness, and they remember sharp words. A grudge can grow into a row. After that they sulk.::Mereka ingat kebaikan, dan juga kata-kata tajam. Rasa kesal bisa menumpuk jadi pertengkaran. Setelah itu mereka saling merajuk.]]</p></div>
    <div class="card"><h3>[[friends.c.h::Making up::Berbaikan]]</h3><p>[[friends.c.p::Most of them make up by themselves after a while. Stand between the two and press E to help.::Biasanya mereka berbaikan sendiri setelah beberapa lama. Berdiri di antara keduanya dan tekan E untuk membantu.]]</p></div>
  </div>

  <h2 id="asks">[[asks.h::Requests::Permintaan]]</h2>
  <p class="dim">[[asks.p::Now and then a Kin comes to you and wants something. Press E to agree or X for not now. They remember your answer, and some thank you with a gift.::Sesekali seorang Kin datang dan ingin sesuatu. Tekan E untuk setuju atau X untuk nanti saja. Mereka ingat jawabanmu, dan ada yang berterima kasih dengan hadiah.]]</p>
  <div class="grid">
""" + "\n".join(f"""    <div class="card"><h3>{icon(ic)} <span>[[asks.{k}.h::{he}::{hi}]]</span></h3><p>[[asks.{k}.p::{pe}::{pi}]]</p></div>"""
                for ic, k, (he, hi), (pe, pi) in ASKS) + f"""
  </div>

  <h2 id="own">[[own.h::On their own::Inisiatif sendiri]]</h2>
  <div class="grid two">
    <div class="card"><p>[[own.p::When the work is done, the Kin think for themselves. They build simple rooms when beds are missing, dig for stone, and go out for ore and news. You see their plans and can clear them or switch them off.::Saat pekerjaan selesai, Kin berpikir sendiri. Mereka membuat ruangan sederhana kalau tempat tidur kurang, menggali batu, dan pergi mencari bijih dan kabar. Rencana mereka terlihat, dan bisa kamu hapus atau matikan.]]</p><p><a class="more" href="colony.html#orders"><span>[[own.a::How to run a colony::Cara mengurus koloni]]</span>{ARROW_SVG}</a></p></div>
  </div>

  <h2 id="ill">[[life.ill.h::Illness::Sakit]]</h2>
  <p class="dim">[[ill.p::Kin fall ill for a reason, and you can see which illness it is from how they carry themselves.::Kin sakit karena ada sebabnya, dan jenis sakitnya kelihatan dari gerak-geriknya.]]</p>
  <div class="grid">
""" + ailments() + f"""
  </div>
  <div class="grid two" style="margin-top:12px">
    <div class="card"><h3>{icon("i_tea")} <span>[[ill.care.h::Care::Perawatan]]</span></h3><p>[[ill.care.p::A warm bed, the right food or drink and a friend at the bedside. Stand beside them with something that helps and press E.::Tempat tidur yang hangat, makanan atau minuman yang cocok, dan teman yang menjaga. Berdirilah di dekatnya sambil membawa obatnya lalu tekan E.]]</p></div>
    <div class="card"><h3>{icon("i_bed")} <span>[[ill.bed.h::In bed::Di tempat tidur]]</span></h3><p>[[ill.bed.p::Someone who is badly ill stops working and goes to bed. Only long neglect can kill, and you are warned first.::Kalau sakitnya sudah parah, mereka berhenti bekerja dan berbaring. Hanya sakit yang lama dibiarkan yang bisa mematikan, dan kamu diperingatkan dulu.]]</p></div>
  </div>

  <h2 id="goodbye">[[bye.h::Saying goodbye::Perpisahan]]</h2>
  <div class="grid two beside">
    {shot("farewell", ("A goodbye", "Perpisahan"), ("A white light rising from a fallen Kin, two friends beside it", "Cahaya putih naik dari Kin yang gugur, dua temannya di sampingnya"), sizes="(max-width: 760px) 100vw, 580px")}
    <div class="card">
      <h3>{icon("i_glowdust")} <span>[[bye.a.h::The light::Cahaya]]</span></h3><p>[[bye.a.p::When a Kin dies, the body rests a while. Then a white soul rises. It may visit a friend before it sinks into the land, and something grows there.::Saat seorang Kin mati, tubuhnya terbaring sebentar. Lalu jiwanya naik sebagai cahaya putih. Kadang ia menghampiri seorang teman sebelum turun ke tanah, dan sesuatu tumbuh di tempat itu.]]</p>
      <h3>{icon("t_grave")} <span>[[bye.b.h::The stone::Batu nisan]]</span></h3><p>[[bye.b.p::A stone stays. Press E to read their name and story, and to take back what they carried.::Batu nisannya tetap berdiri di sana. Tekan E untuk membaca nama dan kisahnya, dan mengambil lagi barang yang ia bawa.]]</p>
      <h3>{icon("t_flower")} <span>[[bye.c.h::The others::Yang ditinggalkan]]</span></h3><p>[[bye.c.p::Friends stand by and mourn. They visit the stone, and they comfort each other.::Teman-temannya berduka. Mereka mengunjungi batu itu dan saling menghibur.]]</p>
    </div>
  </div>
</main>
"""

SEASONS = [
    # picture, name, what it brings (as the game says it on the first morning)
    ("spring", ("Spring", "Musim semi"), ("The ice breaks up and the woods flower. Frost can still come back for a night.",
                                          "Es mulai pecah dan hutan berbunga. Embun beku kadang masih datang di malam hari.")),
    ("summer", ("Summer", "Musim panas"), ("Long days and full berry bushes. Storms build fast in the heat.",
                                           "Siang yang panjang dan semak beri yang lebat. Saat panas, badai cepat datang.")),
    ("autumn", ("Autumn", "Musim gugur"), ("Mushrooms are up and dead wood lies about. Fill the Stores before the cold.",
                                           "Jamur bermunculan dan kayu mati berserakan. Isi Stores sebelum dingin datang.")),
    ("winter", ("Winter", "Musim dingin"), ("Nothing grows under the open sky. The lakes freeze, thin at first.",
                                            "Tidak ada yang tumbuh di bawah langit terbuka. Danau membeku, awalnya tipis.")),
]
CALENDAR = [
    # icon, key, name, none to full for spring, summer, autumn and winter
    ("i_barley", "crops", ("Crops outside", "Tanaman di luar"), quarter("grow")),
    ("i_berry", "berries", ("Berries", "Beri"), quarter("berry")),
    ("t_flower", "flowers", ("Flowers", "Bunga"), quarter("bloom")),
    ("i_mushroom", "mushrooms", ("Mushrooms, dead wood", "Jamur, kayu mati"), [0, 0, 3, 0]),
    ("i_glowpot", "light", ("Daylight", "Panjang siang"), quarter("light", -0.5)),
    ("i_thunderpot", "storms", ("Storms", "Badai"), quarter("storm", -0.5)),
    ("i_cloudstone", "fog", ("Fog", "Kabut"), quarter("fog", -0.5)),
    ("t_lake_ice", "ice", ("Ice on the lakes", "Es di danau"), [1, 0, 0, 3]),
]
COUNTRIES = [
    ("green", ("Green woods", "Hutan hijau"), ("A real summer and a real winter.", "Musim panas dan musim dinginnya benar-benar terasa.")),
    ("snow", ("Snowfields", "Padang salju"), ("White for most of the year. It barely thaws.", "Putih hampir sepanjang tahun. Saljunya jarang mencair.")),
    ("red", ("Red woods", "Hutan merah"), ("Red and gold from the first leaf to the last.", "Merah dan emas dari daun pertama sampai yang terakhir.")),
    ("dunes", ("Dunes", "Gurun"), ("Burning days. In winter the nights freeze.", "Siangnya terik. Di musim dingin, malamnya membeku.")),
    ("heath", ("Heath", "Padang heath"), ("A mild summer, then a hard winter.", "Musim panasnya sejuk, musim dinginnya keras.")),
    ("fens", ("Fens", "Rawa"), ("Mist all year, thickest in autumn.", "Berkabut sepanjang tahun, paling tebal di musim gugur.")),
    ("peaks", ("High peaks", "Puncak tinggi"), ("Cool in summer. The snow comes early.", "Sejuk di musim panas. Saljunya datang lebih awal.")),
    ("ash", ("Ash fields", "Padang abu"), ("Warm ground. It never freezes.", "Tanahnya hangat dan tidak pernah membeku.")),
]


def cells(n):
    return f'<span class="cells" role="img" aria-label="{n} / 3">' + "".join(f'<i class="l{n}"></i>' if k < n else "<i></i>" for k in range(3)) + "</span>"


def fishes():
    """The fish and what they like, from the game's data."""
    where = {
        "trout": ("Green woods and red woods", "Hutan hijau dan hutan merah"),
        "mudcat": ("Any water", "Air mana saja"),
        "glowfin": ("Glowmoss Gardens, Chime Caves, Drowned Halls", "Glowmoss Gardens, Chime Caves, Drowned Halls"),
        "deepfish": ("The deep layers", "Lapisan yang dalam"),
        "emberling": ("Lava, with an Emberglass Rod", "Lava, dengan Emberglass Rod"),
    }
    text, rows = rules("fish"), []
    likes = {}
    for bait, fish in re.findall(r'item:\s*"(\w+)",\s*wait:[^)]*likes:\s*"(\w+)"', text):
        likes.setdefault(fish, []).append(NAME[bait])
    for f, most in re.findall(r'item:\s*"(\w+)",\s*min:[^)]*max:\s*([\d.]+)', text):
        if f not in where:
            continue  # it lives under the ice
        en, id_ = where[f]
        rows.append(f"""<tr><td>{icon("i_" + f)}</td><td><b>{NAME[f]}</b></td><td>[[fish.{f}::{en}::{id_}]]</td><td>{", ".join(likes[f])}</td><td>{float(most):g} kg</td></tr>""")
    return "\n".join(rows)


def ice_fishes():
    """The fish under the ice: their hour and their water, from the game's data."""
    hours = {"Day": ("By day", "Siang hari"), "Night": ("In the dark", "Saat gelap"), "Twilight": ("Dawn and dusk", "Subuh dan senja")}
    water = {"smelt": ("Near the bank, in schools", "Dekat tepi, bergerombol"), "burbot": ("Over deep water", "Di air yang dalam"),
             "rime_pike": ("Far out", "Jauh di tengah")}
    rows = []
    for f, most, hour in re.findall(r'item:\s*"(\w+)",\s*min:[^)]*max:\s*([\d.]+).*?\n\s*ice: Some\(\(bite: \w+, hour: (\w+)', rules("fish")):
        (we, wi), (he, hi) = water[f], hours[hour]
        rows.append(f"""<tr><td>{icon("i_" + f)}</td><td><b>{NAME[f]}</b></td><td>[[fish.{f}.when::{he}::{hi}]]</td><td>[[fish.{f}::{we}::{wi}]]</td><td>{float(most):g} kg</td></tr>""")
    assert len(rows) == len(water)
    return "\n".join(rows)


YEAR = page_head("t_flower", "year", "Musim", "Seasons", "Empat musim", "Four seasons",
                 "Setahun ada 24 hari, sekitar empat jam bermain. Dunia baru dimulai di awal musim semi.",
                 "A year has 24 days, about four hours of play. A new world begins early in spring.") + f"""
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{{{toc::On this page::Di halaman ini}}}}">
    <a href="#seasons">[[toc.seasons::The seasons::Empat musim]]</a><a href="#stores">[[toc.stores::Harvest and stores::Panen dan persediaan]]</a><a href="#cold">[[toc.cold::Cold and heat::Dingin dan panas]]</a><a href="#winter">[[toc.winter::Before winter::Sebelum musim dingin]]</a><a href="#water">[[toc.water::Lakes, rivers and seas::Danau, sungai dan laut]]</a><a href="#ice">[[toc.ice::On the ice::Di atas es]]</a><a href="#fishing">[[toc.fishing::Fishing::Memancing]]</a><a href="#icefishing">[[toc.icefishing::Through the ice::Lewat lubang es]]</a>
  </nav>

  <h2 id="seasons">[[seasons.h::The same hill, four times::Bukit yang sama, empat kali]]</h2>
  <div class="gallery pairs">
""" + "\n".join(shot(f"year_{k}", name, (f"The woods in {name[0].lower()}", f"Hutan di {name[1].lower()}"), note, sizes="(max-width: 760px) 100vw, 580px")
                for k, name, note in SEASONS) + f"""
  </div>
  <p class="dim" style="margin-top:20px">[[seasons.p::Each season lasts six days and slides into the next. One day in six is out of character: a cold snap, a mild spell or a heat wave.::Tiap musim berlangsung enam hari dan perlahan berganti. Satu dari enam hari cuacanya lain sendiri: tiba-tiba dingin, hangat, atau panas sekali.]]</p>
  <p class="dim">[[turf.p::The grass on top of the ground turns with the year, and every land grows its own.::Rumput di permukaan tanah ikut berubah mengikuti musim, dan tiap negeri punya rumputnya sendiri.]]</p>
  <div class="card scroll"><table class="plain year"><thead><tr><th colspan="2"></th>""" + "".join(f"<th>[[cal.{k}::{e}::{i}]]</th>" for k, (e, i), _ in SEASONS) + """</tr></thead><tbody>
""" + "\n".join(f"""<tr><td>{icon(ic, 24)}</td><td><b>[[cal.{k}::{e}::{i}]]</b></td>""" + "".join(f"<td>{cells(n)}</td>" for n in row) + "</tr>"
                for ic, k, (e, i), row in CALENDAR) + """
  </tbody></table></div>
  <h3 style="margin-top:1.6em">[[seasons.lands::Each land in its own way::Tiap negeri dengan caranya sendiri]]</h3>
  <div class="grid">
""" + "\n".join(f"""    <div class="card"><h3>[[cap.land_{k}::{e}::{i}]]</h3><p>[[cal.land.{k}::{pe}::{pi}]]</p></div>""" for k, (e, i), (pe, pi) in COUNTRIES) + f"""
  </div>

  <h2 id="stores">[[stores.h::Harvest and stores::Panen dan persediaan]]</h2>
  <p class="dim">[[stores.p::Winter is long and little can be found outside. The game tells you three days before it comes.::Musim dingin itu panjang dan hanya sedikit makanan di luar. Game memberi tahu tiga hari sebelumnya.]]</p>
  <div class="grid">
    <div class="card"><h3>{icon("i_barley")} <span>[[stores.a.h::Fields::Ladang]]</span></h3><p>[[stores.a.p::Under the open sky plants rush in summer, slow down in autumn and rest in winter. They do not die.::Di bawah langit terbuka tanaman tumbuh cepat di musim panas, melambat di musim gugur dan beristirahat di musim dingin. Mereka tidak mati.]]</p></div>
    <div class="card"><h3>{icon("i_glowcap")} <span>[[stores.b.h::Cellars::Ruang bawah tanah]]</span></h3><p>[[stores.b.p::A few tiles down it is always mild. A garden down there, or in a room with a light, grows all year.::Beberapa petak di bawah tanah suhunya selalu sejuk. Kebun di sana, atau di ruangan yang terang, tumbuh sepanjang tahun.]]</p></div>
    <div class="card"><h3>{icon("i_stew")} <span>[[stores.c.h::Fresh food::Makanan segar]]</span></h3><p>[[stores.c.p::Berries, mushrooms, raw meat and fish go off a little every night, faster in the heat. Cooked food keeps.::Beri, jamur, daging mentah dan ikan membusuk sedikit demi sedikit tiap malam, lebih cepat saat panas. Makanan matang awet.]]</p></div>
    <div class="card"><h3>{icon("i_ice")} <span>[[stores.d.h::Frost and ice::Udara beku dan es]]</span></h3><p>[[stores.d.p::In the frost fresh food keeps. In the warm months a block of ice in the Stores keeps 20 pieces for a night, and melts.::Di udara beku, makanan segar awet. Di bulan yang hangat, satu balok es di Stores mengawetkan 20 makanan selama semalam, lalu mencair.]]</p></div>
  </div>

  <h2 id="cold">[[cold.h::Cold, heat and warm clothes::Dingin, panas dan pakaian hangat]]</h2>
  <p class="dim">[[cold.p::Everybody feels the weather, you as well. A sign under the day tells you when you are cold or hot.::Semua orang merasakan cuaca, termasuk kamu. Tanda di bawah penunjuk hari memberi tahu kalau kamu kedinginan atau kepanasan.]]</p>
  <div class="grid two">
    {shot("coats", ("Coats in the snow", "Bermantel di tengah salju"), ("Kin in warm coats and hats standing in the snow", "Para Kin bermantel dan bertopi hangat di tengah salju"), sizes="(max-width: 760px) 100vw, 580px")}
    <div class="card">
      <h3>[[cold.a.h::What it does::Akibatnya]]</h3><p>[[cold.a.p::A little cold only shows: breath in the air, stamping feet. Really cold or hot, people work slower and tire sooner. Kin left out in the cold for long fall ill. It never takes your health.::Kalau cuma sedikit dingin, yang terlihat hanya napas beruap dan kaki yang diketuk-ketukkan. Kalau sangat dingin atau panas, kerja jadi lambat dan cepat lelah. Kin yang lama dibiarkan kedinginan bisa jatuh sakit. Nyawamu tidak berkurang.]]</p>
      <h3>[[cold.b.h::What helps::Yang membantu]]</h3><p>[[cold.b.p::A fire or a room warms. Shade and water cool. Hard work keeps you warm.::Api dan ruangan menghangatkan. Tempat teduh dan air menyejukkan. Kerja keras bikin badan tetap hangat.]]</p>
    </div>
  </div>
  <div class="grid" style="margin-top:12px">
    <div class="card"><h3>{icon("i_warm_coat")} <span>Warm Coat</span></h3><p>[[cold.coat.p::{cost("warm_coat")[0]} at a Workbench. Or {cost("warm_coat", 1)[0]}.::{cost("warm_coat")[1]} di Workbench. Atau {cost("warm_coat", 1)[1]}.]]</p></div>
    <div class="card"><h3>{icon("i_warm_hat")} <span>Warm Hat</span></h3><p>[[cold.hat.p::{cost("warm_hat")[0]} at a Workbench. Or {cost("warm_hat", 1)[0]}.::{cost("warm_hat")[1]} di Workbench. Atau {cost("warm_hat", 1)[1]}.]]</p></div>
    <div class="card"><h3>{icon("i_straw_hat")} <span>Straw Hat</span></h3><p>[[cold.straw.p::{cost("straw_hat")[0]} at a Workbench. It helps against the heat.::{cost("straw_hat")[1]} di Workbench. Untuk menahan panas.]]</p></div>
  </div>
  <p class="dim" style="margin-top:14px">[[cold.wear.p::Keep them in your pack and you put them on when it is time. Kin take theirs from the Stores and make some before winter if they have hide or fibre.::Simpan di tasmu, nanti dipakai sendiri saat waktunya. Kin mengambil dari Stores, dan membuatnya sebelum musim dingin kalau ada kulit atau serat.]]</p>

  <h2 id="winter">[[winter.h::Getting ready for winter::Bersiap menghadapi musim dingin]]</h2>
  <p class="dim">[[winter.p::Your Kin see it coming and get ready by themselves.::Para Kin tahu musim dingin akan datang dan bersiap sendiri.]]</p>
  <div class="grid">
    <div class="card"><h3>{icon("i_wood")} <span>[[winter.a.h::Lay in::Menimbun]]</span></h3><p>[[winter.a.p::From the end of summer they want more food, wood, coal and torches in the Stores.::Sejak akhir musim panas, mereka mengumpulkan lebih banyak makanan, kayu, batu bara dan obor di Stores.]]</p></div>
    <div class="card"><h3>{icon("i_barley")} <span>[[winter.b.h::Bring it in::Panen terakhir]]</span></h3><p>[[winter.b.p::In the last two days of autumn everything ripe outside comes in. Nobody sows in frozen ground.::Di dua hari terakhir musim gugur, semua yang sudah matang di luar dipanen. Tidak ada yang menanam di tanah beku.]]</p></div>
    <div class="card"><h3>{icon("i_warm_coat")} <span>[[winter.c.h::Coats and roofs::Mantel dan atap]]</span></h3><p>[[winter.c.p::Whoever has no coat gets one, and holes in the roofs people sleep under are closed.::Yang belum punya mantel dibuatkan, dan lubang di atap tempat mereka tidur ditutup.]]</p></div>
    <div class="card"><h3>{icon("i_glowpot")} <span>[[winter.d.h::How you stand::Sejauh mana persiapannya]]</span></h3><p>[[winter.d.p::Three days and one day before winter you hear how many days of food there are and who has no coat. The Colony panel says it too.::Tiga hari dan satu hari sebelum musim dingin, kamu diberi tahu sisa hari persediaan makanan dan siapa yang belum punya mantel. Panel Koloni juga menampilkannya.]]</p></div>
    <div class="card"><h3>{icon("i_glowcap")} <span>[[winter.e.h::Where you help::Yang bisa kamu bantu]]</span></h3><p>[[winter.e.p::A cellar or a lit room where crops grow all year, a roof for everyone, and a hunt before the snow.::Ruang bawah tanah atau ruangan terang tempat tanaman tumbuh sepanjang tahun, atap untuk semua orang, dan berburu sebelum salju turun.]]</p></div>
  </div>

  <h2 id="water">[[water.h::Lakes, rivers and seas::Danau, sungai dan laut]]</h2>
  <div class="grid two">
    {shot("lake_summer", ("A lake in summer", "Danau di musim panas"), ("Kin swimming in a lake below the woods", "Para Kin berenang di danau di bawah hutan"), sizes="(max-width: 760px) 100vw, 580px")}
    {shot("lake_winter", ("The same lake in winter", "Danau yang sama di musim dingin"), ("Drilling a hole into the ice of a frozen lake", "Mengebor lubang di es danau yang membeku"), sizes="(max-width: 760px) 100vw, 580px")}
  </div>
  <div class="grid" style="margin-top:12px">
    <div class="card"><h3>[[water.a.h::Where they lie::Letaknya]]</h3><p>[[water.a.p::Every new world has a pond near home and a lake within a walk. Further out lie rivers, warm springs, the pools of the fens and a sea.::Tiap dunia baru punya kolam di dekat rumah dan danau yang tidak jauh. Lebih jauh lagi ada sungai, mata air hangat, kolam-kolam rawa dan laut.]]</p></div>
    <div class="card"><h3>[[water.b.h::From the top down::Dari atas ke bawah]]</h3><p>[[water.b.p::In the cold, water freezes from the banks and from the top. First comes a thin skin, then one to three tiles of ice. There is always water left below.::Saat dingin, air membeku dari tepi dan dari atas. Mula-mula hanya lapisan tipis, lalu es setebal satu sampai tiga petak. Di bawahnya selalu ada air.]]</p></div>
    <div class="card"><h3>[[water.d.h::Clear and white::Bening dan putih]]</h3><p>[[water.d.p::Young ice is clear and dark, and you see weeds and fish under it. White ice is old and thick.::Es muda bening dan gelap, sehingga ganggang dan ikan di bawahnya kelihatan. Es putih sudah tua dan tebal.]]</p></div>
    <div class="card"><h3>[[water.c.h::What freezes::Yang membeku]]</h3><p>[[water.c.p::Ponds and lakes do, rivers later. A sea hardly ever, a warm spring never.::Kolam dan danau membeku, sungai belakangan. Laut hampir tidak pernah, mata air hangat tidak pernah.]]</p></div>
  </div>

  <h2 id="ice">[[ice.h::On the ice::Di atas es]]</h2>
  <div class="grid">
    <div class="card"><h3>{icon("t_lake_ice")} <span>[[ice.a.h::Solid ice::Es tebal]]</span></h3><p>[[ice.a.p::It carries anyone, and it is slippery.::Kuat menahan siapa saja, dan licin.]]</p></div>
    <div class="card"><h3>{icon("t_thin_ice")} <span>[[ice.b.h::Thin ice::Es tipis]]</span></h3><p>[[ice.b.p::It creaks and gives way under whoever stands still. A crack runs out first, so there is a second to step back. In spring all ice turns grey and thin.::Berderit lalu pecah di bawah siapa saja yang diam di tempat. Retakannya menjalar dulu, jadi masih ada sedetik untuk mundur. Di musim semi semua es jadi abu-abu dan tipis.]]</p></div>
    <div class="card"><h3>{icon("i_ice_auger")} <span>[[ice.c.h::Holes::Lubang]]</span></h3><p>[[ice.c.p::Any tool makes one, each at its own pace. An Ice Auger drills a clean hole in two seconds, however thick the ice is. It freezes shut again unless a line or a fire keeps it open.::Semua alat bisa membuatnya, ada yang cepat, ada yang lambat. Ice Auger mengebor lubang rapi dalam dua detik, setebal apa pun esnya. Lubangnya membeku lagi, kecuali ada senar pancing atau api yang menjaganya.]]</p></div>
    <div class="card"><h3>{icon("t_reed")} <span>[[ice.d.h::Under the ice::Di bawah es]]</span></h3><p>[[ice.d.p::If you fall in, swim up. Your head breaks through from below.::Kalau tercebur, berenanglah ke atas. Kepalamu bisa menembus es dari bawah.]]</p></div>
  </div>

  <h2 id="fishing">[[fishing.h::Fishing::Memancing]]</h2>
  <div class="grid two beside">
    {shot("angler", ("A big one", "Ikan besar"), ("A big trout leaping at the end of the line", "Ikan trout besar melompat di ujung senar"), sizes="(max-width: 760px) 100vw, 580px")}
    <div class="card">
      <h3>[[fishing.a.h::Cast::Lempar kail]]</h3><p>[[fishing.a.p::Hold a rod and click on water. Click again when the float goes under.::Pegang joran dan klik air. Klik lagi saat pelampungnya tenggelam.]]</p>
      <h3>[[fishing.b.h::Reel::Gulung senar]]</h3><p>[[fishing.b.p::Small fish come straight in. Big ones fight. Hold the mouse to reel, and ease off before the line turns red.::Ikan kecil langsung terangkat. Ikan besar melawan. Tahan mouse untuk menggulung, dan lepaskan sebelum senar memerah.]]</p>
      <h3>[[fishing.c.h::Lean::Condongkan joran]]</h3><p>[[fishing.c.p::Lean the rod against a run with A and D. The words by the fish tell you what to do.::Condongkan joran melawan arah larinya dengan A dan D. Kata-kata di dekat ikan memberi tahu apa yang harus dilakukan.]]</p>
    </div>
  </div>
  <div class="grid" style="margin-top:12px">
    <div class="card"><h3>[[fishing.d.h::Every fish has a temper::Tiap ikan punya watak]]</h3><p>[[fishing.d.p::One runs for the far bank, one goes down like a stone, one sits on the bottom and thinks. It may change its mind.::Ada yang lari ke seberang, ada yang menukik seperti batu, ada yang diam di dasar. Dan mereka bisa berubah pikiran.]]</p></div>
    <div class="card"><h3>[[fishing.e.h::Friends help::Teman membantu]]</h3><p>[[fishing.e.p::Kin close to you grab hold and pull with you.::Kin di dekatmu ikut memegang dan menarik.]]</p></div>
    <div class="card"><h3>[[fishing.f.h::Bait::Umpan]]</h3><p>[[fishing.f.p::What lies in the slot after the rod is your bait. The hour, the rain and the depth count too.::Benda di slot setelah joran adalah umpanmu. Waktu, hujan dan kedalaman juga berpengaruh.]]</p></div>
  </div>
  <div class="grid" style="margin-top:12px">
    <div class="card"><h3>[[fishing.g.h::How a catch ends::Akhir tangkapan]]</h3><p>[[fishing.g.p::The fight decides it. The fish may land in your arms, slap you with its tail, slip out of wet hands, drop on your head or fly over you. A heavy one knocks anybody over.::Semua ditentukan oleh perlawanannya. Ikan bisa mendarat di pelukanmu, menampar dengan ekornya, lepas dari tangan basah, jatuh di kepalamu atau melayang melewatimu. Ikan yang berat bisa menjatuhkan siapa saja.]]</p></div>
  </div>
  <div class="card scroll" style="margin-top:12px"><table class="plain"><thead><tr><th colspan="2">[[fish.h.name::Fish::Ikan]]</th><th>[[fish.h.where::Lives in::Tempat hidup]]</th><th>[[fish.h.likes::Likes::Suka]]</th><th>[[fish.h.most::Up to::Sampai]]</th></tr></thead><tbody>
{fishes()}
  </tbody></table></div>

  <h2 id="icefishing">[[icefish.h::Fishing through the ice::Memancing lewat lubang es]]</h2>
  <div class="grid two beside">
    {shot("icefish", ("At the hole", "Di tepi lubang"), ("Fishing through a hole in a frozen lake", "Memancing lewat lubang di danau yang membeku"), sizes="(max-width: 760px) 100vw, 580px")}
    <div class="card">
      <h3>[[icefish.a.h::Make a hole::Buat lubang]]</h3><p>[[icefish.a.p::Any tool does it, an Ice Auger in two seconds. The line goes through a hole and nowhere else. A cast on closed ice only slides.::Alat apa saja bisa, Ice Auger cuma butuh dua detik. Senar hanya bisa masuk lewat lubang. Lemparan ke es yang tertutup cuma meluncur.]]</p>
      <h3>[[icefish.b.h::Watch the float::Perhatikan pelampung]]</h3><p>[[icefish.b.p::Bites are slow and quiet. The float trembles, lies too still or goes down. A shadow in the hole comes before the bite.::Ikan menggigit pelan-pelan. Pelampungnya bergetar, diam tak wajar, atau tenggelam. Sebelum menggigit, ada bayangan lewat di lubang.]]</p>
      <h3>[[icefish.c.h::A big one::Ikan besar]]</h3><p>[[icefish.c.p::The edge of the hole wears a tight line. A big fish needs a wider hole: hold the right mouse button, or let a friend widen it. When the hole freezes over, click to break it.::Tepi lubang menggerus senar yang tegang. Ikan besar butuh lubang lebih lebar: tahan klik kanan, atau biarkan teman yang melebarkannya. Kalau lubangnya membeku lagi, klik untuk memecahnya.]]</p>
    </div>
  </div>
  <div class="card scroll" style="margin-top:12px"><table class="plain"><thead><tr><th colspan="2">[[fish.h.name::Fish::Ikan]]</th><th>[[fish.h.when::When::Kapan]]</th><th>[[fish.h.water::Where::Di mana]]</th><th>[[fish.h.most::Up to::Sampai]]</th></tr></thead><tbody>
{ice_fishes()}
  </tbody></table></div>
</main>
"""

LANDS = [
    # picture, name, who and what is there
    ("green", ("Green woods", "Hutan hijau"), ("Tall trees, berries, hares and Rootboars.", "Pohon tinggi, beri, kelinci dan Rootboar.")),
    ("snow", ("Snowfields", "Padang salju"), ("Pines, frozen ponds and Frost Wolves.", "Pohon pinus, kolam beku dan Frost Wolf.")),
    ("red", ("Red woods", "Hutan merah"), ("Old red trees, and Rootboars below them.", "Pohon-pohon merah yang tua, dengan Rootboar di bawahnya.")),
    ("dunes", ("Dunes", "Gurun"), ("Cactus, sand haze and Dune Scuttlers.", "Kaktus, kabut pasir dan Dune Scuttler.")),
    ("heath", ("Heath", "Padang heath"), ("Wide and windy. Heath Foxes steal.", "Luas dan berangin. Heath Fox di sini suka mencuri.")),
    ("fens", ("Fens", "Rawa"), ("Shallow pools and reeds. Reedbacks lie in wait.", "Kolam dangkal dan alang-alang. Reedback mengintai di sana.")),
    ("peaks", ("High peaks", "Puncak tinggi"), ("Snow, bare rock and Crag Rams, which charge.", "Salju, batu cadas dan Crag Ram yang suka menyeruduk.")),
    ("ash", ("Ash fields", "Padang abu"), ("Grey slopes, warm springs and Ashlings.", "Lereng kelabu, mata air hangat dan Ashling.")),
]
LAND_ALT = {
    "green": ("Travellers on a green hill, forests and mountains far behind them", "Pengelana di bukit hijau, jauh di belakangnya hutan dan gunung"),
    "snow": ("Travellers between snowy pines", "Pengelana di antara pohon pinus bersalju"),
    "red": ("Travellers in a wood of red and golden trees by a lake", "Pengelana di hutan merah dan emas di tepi danau"),
    "dunes": ("Travellers in the dunes, sharp mountains far behind them", "Pengelana di gurun, jauh di belakangnya pegunungan yang tajam"),
    "heath": ("Travellers on the purple heath, a white cliff and the sea far behind them", "Pengelana di padang heath yang ungu, jauh di belakangnya tebing putih dan laut"),
    "fens": ("Travellers under a willow, pools and reeds behind them", "Pengelana di bawah pohon willow, di belakangnya kolam dan alang-alang"),
    "peaks": ("Travellers between snowy ridges, a white mountain far behind them", "Pengelana di antara punggung bukit bersalju, jauh di belakangnya gunung putih"),
    "ash": ("Travellers climbing a slope of ash, steam rising behind them", "Pengelana mendaki lereng abu, di belakangnya uap mengepul"),
}
VIEWS = [
    ("A camp by a lake, a flat mountain with a waterfall far behind it", "Kemah di tepi danau, jauh di belakangnya gunung datar dengan air terjun"),
    ("A camp by a lake, a long wall of pale rock far behind it", "Kemah di tepi danau, jauh di belakangnya dinding batu pucat yang panjang"),
    ("A camp by a lake, misty hills and more water far behind it", "Kemah di tepi danau, jauh di belakangnya bukit berkabut dan danau lain"),
    ("A camp by a lake, a mountain with snow on it far behind it", "Kemah di tepi danau, jauh di belakangnya gunung bersalju"),
]
CAVES = [
    # picture, name, layer, what one sees
    ("rootways", "Rootways", 1, ("A camp below giant roots, white crystals glowing beside it", "Kemah di bawah akar raksasa, di sampingnya kristal putih bersinar")),
    ("stonewood", "Stonewood", 1, ("A camp inside a wood of stone", "Kemah di dalam hutan yang membatu")),
    ("chime", "Chime Caves", 2, ("A camp in front of tall crystals", "Kemah di depan kristal-kristal tinggi")),
    ("glowmoss", "Glowmoss Gardens", 2, ("A camp under giant glowing mushrooms", "Kemah di bawah jamur raksasa yang bercahaya")),
    ("weft", "Weft", 2, ("A camp among hanging threads", "Kemah di antara benang-benang yang menggantung")),
    ("drowned", "Drowned Halls", 3, ("A camp in front of old arches and falling water", "Kemah di depan lengkungan tua dan air terjun")),
    ("frost", "Frost Hollows", 3, ("A camp on an old bridge in the ice", "Kemah di jembatan tua di tengah es")),
    ("salt", "Salt Halls", 3, ("A camp on pale salt, mist behind it", "Kemah di atas garam pucat, di belakangnya kabut")),
    ("ember", "Emberdeep", 4, ("A camp on glowing rock, lava falling behind it", "Kemah di atas batu membara, di belakangnya lava mengalir jatuh")),
    ("ossuary", "Amber Ossuary", 4, ("A camp between ribs as big as houses", "Kemah di antara tulang rusuk sebesar rumah")),
    ("rust", "Rust Fens", 4, ("A camp in front of old rusty machines", "Kemah di depan mesin-mesin tua yang berkarat")),
    ("hush", "Hush", 5, ("A white fire in a grey cavern without colour", "Api putih di gua kelabu tanpa warna")),
]


WORLD = page_head("t_trunk", "world", "Dunia", "World", "Dunia tanpa ujung", "An endless world",
                  "Tanah dibuat dari seed saat kamu menjelajah. Seed yang sama selalu memberi dunia yang sama.",
                  "The land is made from the seed as you travel. The same seed always gives the same world.") + """
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{toc::On this page::Di halaman ini}}">
    <a href="#lands">[[toc.lands::Eight lands::Delapan negeri]]</a><a href="#views">[[toc.views::Views::Pemandangan]]</a><a href="#layers">[[toc.layers::Layers::Lapisan]]</a><a href="#below">The Below</a><a href="#time">[[toc.time::Days and weather::Hari dan cuaca]]</a><a href="#omens">[[toc.omens::Omens::Pertanda]]</a><a href="#places">[[toc.places::Places::Tempat]]</a><a href="#stir">Stir</a>
  </nav>
  <div class="grid" style="margin-top:20px">
    <div class="card"><h3>[[w.f1.h::No edges::Tanpa batas]]</h3><p>[[w.f1.p::There is no end to the left or right. Home is gentle. The further you go, the stronger the creatures and the better the finds.::Ke kiri dan kanan tidak ada ujungnya. Di sekitar rumah masih tenang. Makin jauh kamu pergi, makin kuat makhluknya dan makin bagus temuannya.]]</p></div>
    <div class="card"><h3>[[w.f4.h::No ceiling::Tanpa atap]]</h3><p>[[w.f4.p::Peaks rise past the clouds. Floating stones hang above them, with things that grow nowhere else.::Puncak-puncak menembus awan. Di atasnya melayang batu-batu besar, dengan tumbuhan yang tidak ada di tempat lain.]]</p></div>
    <div class="card"><h3>[[w.f2.h::No bottom::Tanpa dasar]]</h3><p>[[w.f2.p::Below the surface lie five sealed layers. Under the last one the Below opens, and it never ends.::Di bawah permukaan ada lima lapisan bersegel. Di bawah lapisan terakhir terbuka the Below, dan ia tidak pernah berakhir.]]</p></div>
    <div class="card"><h3>[[w.f3.h::A living world::Alam yang hidup]]</h3><p>[[w.f3.p::Water and lava flow. Where they meet they make Obsidian. Sand falls. Noise can bring down loose ceilings.::Air dan lava mengalir. Keduanya bertemu jadi Obsidian. Pasir jatuh. Suara bisa meruntuhkan langit-langit yang rapuh.]]</p></div>
  </div>

  <h2 id="lands">[[lands.h::Eight lands::Delapan negeri]]</h2>
  <p class="dim">[[lands.p::Home lies in one of the first four. Walk far enough and you will cross all of them. Each has its own trees, animals, weather and year.::Rumahmu ada di salah satu dari empat yang pertama. Berjalanlah cukup jauh dan kamu akan melewati semuanya. Masing-masing punya pohon, hewan, cuaca dan musim sendiri.]]</p>
  <div class="gallery four">
LANDS
  </div>

  <h2 id="views">[[views.h::Another view in every world::Pemandangan lain di tiap dunia]]</h2>
  <p class="dim">[[views.p::The far hills, mountains and seas come from your seed too, and they change as you travel. Here is a lake in the green woods of four worlds. You see the view of yours before you begin, when you pick a seed.::Bukit, gunung dan laut di kejauhan juga dibuat dari seed, dan berganti selama kamu berjalan. Ini danau di hutan hijau, di empat dunia yang berbeda. Pemandangan duniamu sudah terlihat sebelum mulai, saat memilih seed.]]</p>
  <div class="gallery pairs">
VIEWS
  </div>
  <div class="grid" style="margin-top:12px">
    <div class="card"><h3>[[views.a.h::Grown trees::Pohon yang tumbuh]]</h3><p>[[views.a.p::Every tree is grown branch by branch. No two are alike.::Tiap pohon tumbuh dahan demi dahan. Tidak ada dua yang sama.]]</p></div>
    <div class="card"><h3>[[views.b.h::Skies::Langit]]</h3><p>[[views.b.p::Mornings and evenings mix their colours anew each day.::Warna pagi dan senja berbeda setiap hari.]]</p></div>
    <div class="card"><h3>[[views.c.h::Caverns::Gua-gua besar]]</h3><p>[[views.c.p::The big caverns underground open onto a far view of their own.::Gua-gua besar di bawah tanah juga punya pemandangan jauhnya sendiri.]]</p></div>
    <div class="card"><h3>[[views.d.h::A calm camera::Kamera yang tenang]]</h3><p>[[views.d.p::The picture keeps still when you jump or walk over rough ground. In a fall it looks ahead.::Gambar tetap tenang saat kamu melompat atau berjalan di tanah yang tidak rata. Saat jatuh, kamera melihat lebih dulu ke bawah.]]</p></div>
  </div>

  <h2 id="layers">[[layers.h::Layers underground::Lapisan di bawah tanah]]</h2>
  <p class="dim">[[layers.p::Each world picks the biomes of its layers, and far from home they change. Each layer is about 260 to 400 tiles thick, and deeper ones are thicker.::Tiap dunia memilih bioma lapisannya, dan jauh dari rumah biomanya berganti. Tiap lapisan sekitar 260 sampai 400 petak tebalnya, makin dalam makin tebal.]]</p>
  <div class="layers" id="layers-list"></div>
  <div class="gallery four small" style="margin-top:12px">
CAVES
  </div>

  <h2 id="below">The Below</h2>
  <div class="grid">
    <div class="card"><h3>[[below.a.h::One stratum after another::Strata demi strata]]</h3><p>[[below.a.p::Under the last seal the ground goes on for ever. Each stratum has its own name, stone, ore and creatures, and one or two rules of its own.::Di bawah segel terakhir tanah berlanjut tanpa akhir. Tiap strata punya nama, batu, bijih dan makhluk sendiri, serta satu atau dua aturan sendiri.]]</p></div>
    <div class="card"><h3>[[below.b.h::Gates::Gerbang]]</h3><p>[[below.b.p::Every fourth stratum ends at a gate. Make its key from what the strata above hold and beat its Warden. No two Wardens fight alike.::Tiap strata keempat berakhir di gerbang. Buat kuncinya dari isi strata di atasnya dan kalahkan Warden penjaganya. Tidak ada dua Warden yang bertarung sama.]]</p></div>
    <div class="card"><h3>[[below.c.h::Tempering::Tempa]]</h3><p>[[below.c.p::Harkstone is found only here. At the Forge it makes a tool, weapon or garb better, step after step, without limit.::Harkstone hanya ada di sini. Di Forge ia membuat alat, senjata atau pakaian makin baik, setapak demi setapak, tanpa batas.]]</p></div>
    <div class="card"><h3>[[below.d.h::Nothing ends the world::Tidak ada yang mengakhiri dunia]]</h3><p>[[below.d.p::Creatures grow stronger with depth, and so can you. If everyone falls, a wanderer finds the fire and takes up the Lantern.::Makhluk makin kuat di kedalaman, dan kamu juga bisa. Jika semua gugur, seorang pengembara menemukan api itu dan mengangkat Lantern.]]</p></div>
  </div>
  <p class="dim" style="margin-top:24px">[[below.twists::The rules a stratum may have::Aturan yang bisa dimiliki sebuah strata]]</p>
  <div class="grid" id="twists-list"></div>

  <h2 id="time">[[time.h::Days, nights and weather::Hari, malam dan cuaca]]</h2>
  <div class="grid">
    <div class="card"><h3>[[t1.h::Days and years::Hari dan tahun]]</h3><p>[[t1.p::A day is 10 minutes, a year 24 days. Explore in the light. At dusk, come home, store your finds and craft.::Satu hari 10 menit, satu tahun 24 hari. Menjelajahlah selagi terang. Saat senja, pulang, simpan barang dan buat alat.]]</p><p><a class="more" href="year.html"><span>[[f.year.a::Seasons, lakes and ice::Musim, danau dan es]]</span>ARROW</a></p></div>
    <div class="card"><h3>[[t2.h::Weather::Cuaca]]</h3><p>[[t2.p::Rain, storms, snow, sand haze, fog and wind. Lightning can fell trees. A storm in the cold is a blizzard.::Hujan, badai, salju, kabut pasir, kabut dan angin. Petir bisa merobohkan pohon. Badai saat dingin jadi badai salju.]]</p></div>
    <div class="card"><h3>[[t3.h::Special nights::Malam khusus]]</h3><p>[[t3.p::Kiln Moon: the moon glows like a forge and everything with teeth comes out. Wickwake: old lights rise and nothing hunts.::Kiln Moon: bulan menyala seperti tungku dan semua yang bergigi keluar. Wickwake: cahaya tua naik dan tidak ada yang berburu.]]</p></div>
    <div class="card"><h3>[[t4.h::When you fall::Saat kamu jatuh]]</h3><p>[[t4.p::If you fall, the Lantern passes to the nearest Kin. Go back and help the one who fell. What they dropped waits there too.::Jika kamu jatuh, Lantern pindah ke Kin terdekat. Kembalilah dan tolong Kin yang jatuh. Barang yang terjatuh juga menunggu di sana.]]</p></div>
  </div>

  <h2 id="omens">[[omens.h::Omens::Pertanda]]</h2>
  <p class="dim">[[omens.p::Every world has one omen that bends a rule.::Tiap dunia punya satu pertanda yang mengubah satu aturan.]]</p>
  <div class="grid" id="omens-list"></div>

  <h2 id="places">[[places.h::Places::Tempat]]</h2>
  <div class="grid" id="places-list"></div>

  <h2 id="stir">Stir</h2>
  <div class="card"><p>[[stir.p::Noise underground raises the Stir bar. When it is high, things come looking, and The Listener hunts by ear. Stand still and it passes. Quiet lets it settle.::Suara di bawah tanah menaikkan bar Stir. Jika tinggi, makhluk datang mencari, dan The Listener berburu lewat suara. Diam saja dan ia akan lewat. Sepi membuat Stir turun.]]</p></div>
</main>
<script src="js/pages.js" defer></script>
"""
for k, v in {
    "LANDS": "\n".join(shot(f"land_{k}", name, LAND_ALT[k], note) for k, name, note in LANDS),
    "VIEWS": "\n".join(f"""<figure class="shot">{pic(f"view_{n}", "(max-width: 760px) 100vw, 580px", f"view_{n}", *alt)}</figure>""" for n, alt in enumerate(VIEWS, 1)),
    "CAVES": "\n".join(shot(f"cave_{k}", (name, name), alt, (f"Layer {n}", f"Lapisan {n}")) for k, name, n, alt in CAVES),
    "ARROW": ARROW_SVG,
}.items():
    WORLD = WORLD.replace(k, v)

NOTFOUND = page_head("t_spike", "nf", "404", "404", "Lorong buntu", "A dead end",
                     "Halaman ini tidak ada. Coba cari, atau kembali ke awal.",
                     "This page does not exist. Try a search, or go back to the start.") + """
<main id="main" class="wrap"><p class="cta"><a class="btn gold big" href="./"><span><b>[[nf.home::Back to the start::Kembali ke awal]]</b></span></a><button class="btn ghost big" type="button" data-search>""" + SEARCH_SVG + """<span><b>[[search.btn::Search::Cari]]</b></span></button></p></main>
"""

DOWNLOAD = f"""
<main id="main" class="wrap dl-page">
  <section class="dl-card" data-dl-go>
    <span class="dl-fire">{icon("t_hearth", 120)}</span>
    <div>
      <h1>Download Cavaria</h1>
      <p data-dl-line>Looking for the newest build.</p>
{os_buttons("page")}
      <div class="cta">
        <a class="btn ghost" href="{REPO}/releases">{TAG_SVG}<span>[[home.all::All releases::Semua rilis]]</span></a>
      </div>
      <ul class="dl-notes">
        <li>[[dl.win::Windows: if it warns about an unknown app, pick More info, then Run anyway.::Windows: kalau muncul peringatan aplikasi tak dikenal, pilih More info, lalu Run anyway.]]</li>
        <li>[[dl.mac2::Mac: open the .dmg and drag Cavaria to Applications. The app is not signed yet, so the first time, right-click it and pick Open.::Mac: buka file .dmg lalu seret Cavaria ke Applications. Aplikasinya belum ditandatangani, jadi saat pertama, klik kanan lalu pilih Open.]]</li>
        <li>[[dl.linux::Linux: make the AppImage runnable (chmod +x) and open it.::Linux: jadikan AppImage bisa dijalankan (chmod +x) lalu buka.]]</li>
        <li>[[dl.sums::Each release lists SHA256SUMS to check a download.::Tiap rilis punya SHA256SUMS untuk memeriksa unduhan.]]</li>
      </ul>
    </div>
  </section>
</main>
<script src="js/download.js" defer></script>
"""

PAGES = {
    # page: English title, Indonesian title, description, body
    "index": ("Cavaria", "Cavaria", "Cavaria is a 2D mining and colony game. Dig deep, build a home and lead a small crew of miners in an endless world.", home()),
    "start": ("Start", "Mulai", "The first ten steps in Cavaria, from bare hands to the first night.", START),
    "controls": ("Controls", "Kontrol", "Every key and mouse button in Cavaria.", CONTROLS),
    "chat": ("Chat", "Chat", "Talk and commands in Cavaria: what Enter and slash do, every command and who may use it.", CHAT),
    "items": ("Items", "Item", "Every item in Cavaria, with how to get it and what it is for.", ITEMS),
    "blocks": ("Blocks", "Blok", "Every block, ore and plant in Cavaria.", BLOCKS),
    "creatures": ("Creatures", "Makhluk", "Every creature in Cavaria, where it lives and what it drops.", CREATURES),
    "recipes": ("Recipes", "Resep", "Every recipe in Cavaria, by station.", RECIPES),
    "colony": ("Colony", "Koloni", "Run a colony in Cavaria: the Lantern, jobs and orders, raids, homes and other clans.", COLONY),
    "kin": ("Kin", "Kin", "The life of the Kin in Cavaria: moods, friends and quarrels, requests and saying goodbye.", KIN),
    "world": ("World", "Dunia", "The endless world of Cavaria: eight lands, far views, layers, weather, nights and places.", WORLD),
    "year": ("Seasons", "Musim", "The year in Cavaria: four seasons, harvest and stores, lakes, ice and fishing.", YEAR),
    "download": ("Download", "Unduh", "Download Cavaria for Windows, macOS or Linux.", DOWNLOAD),
    "404": ("Not found", "Tidak ditemukan", "Page not found.", NOTFOUND),
}

TEXT = re.compile(r"\[\[([\w.-]+)::(.*?)::(.*?)\]\]", re.S)
ATTR = re.compile(r'(<[a-z][^<>]*?)\b([a-z-]+)="\{\{([\w.-]+)::(.*?)::(.*?)\}\}"([^<>]*>)', re.S)
OPEN = re.compile(r"<([a-z0-9]+)([^<>]*)>$")


def keep(key, value):
    if key in ID and ID[key] != value:
        raise SystemExit(f"{key} has two Indonesian texts: {ID[key]!r} and {value!r}")
    ID[key] = value


def render(html):
    # Attributes first. An element may have several: data-i18n-a lists them as attr:key pairs.
    while True:
        m = ATTR.search(html)
        if not m:
            break
        pre, attr, key, a, b, post = m.groups()
        keep(key, b)
        tag = f'{pre}{attr}="{a}"{post}'
        had = re.search(r'data-i18n-a="([^"]*)"', tag)
        if had:
            tag = tag.replace(had.group(0), f'data-i18n-a="{had.group(1)},{attr}:{key}"')
        else:
            tag = f'{pre}{attr}="{a}" data-i18n-a="{attr}:{key}"{post}'
        html = html[:m.start()] + tag + html[m.end():]
    out, pos = [], 0
    for m in TEXT.finditer(html):
        key, a, b = m.groups()
        keep(key, b)
        before = html[pos:m.start()]
        tag = OPEN.search(before)
        if not tag or not html[m.end():].startswith("</"):
            raise SystemExit(f"[[{key}]] must be the whole content of an element")
        before = before[:tag.start()] + f"<{tag.group(1)}{tag.group(2)} data-i18n=\"{key}\">"
        out.append(before + a)
        pos = m.end()
    out.append(html[pos:])
    return "".join(out)


def visible(html):
    """The text a reader sees, for the writing checks."""
    html = re.sub(r"<(script|style)\b.*?</\1>", "", html, flags=re.S)
    return re.sub(r"&\w+;|&#\d+;", " ", re.sub(r"<[^>]+>", " ", html))


def stamp(html):
    """Adds ?v=<hash> to local css and js links, and the id.js hash for site.js, so a visitor with
    an old file in the cache never gets new HTML styled by old CSS."""
    def digest(rel):
        with open(os.path.join(SITE, rel), "rb") as f:
            return hashlib.sha256(f.read()).hexdigest()[:8]
    files = {f"js/{n}": digest(f"js/{n}") for n in os.listdir(os.path.join(SITE, "js")) if n.endswith(".js")}
    files["css/site.css"] = digest("css/site.css")

    def link(m):
        return f'{m[1]}{m[2]}?v={files[m[2]]}"' if m[2] in files else m[0]
    html = re.sub(r'((?:href|src)=")((?:css|js)/[\w.-]+\.(?:css|js))(?:\?v=\w+)?"', link, html)
    return html.replace('<html lang="en">', f'<html lang="en" data-idv="{files["js/id.js"]}">', 1)


def main():
    out = {}
    for name, (ten, tid, desc, body) in PAGES.items():
        html = render(head(name, ten, tid, desc) + body + foot())
        text = visible(html)
        for bad in ("\u2014", "\u2013", ";"):
            assert bad not in text, f"{bad!r} in {name}: {text[max(0, text.index(bad) - 60):text.index(bad) + 20]!r}"
        out[name] = html
    ID["lang.other"] = "EN"
    ID["lang.name"] = "English"
    for k, v in ID.items():
        for bad in ("\u2014", "\u2013", ";"):
            assert bad not in visible(v), f"{bad!r} in Indonesian {k}"
    with open(os.path.join(SITE, "js", "id.js"), "w") as f:
        f.write("// Indonesian for the static pages. Written by tools/pages.py: edit that file, not this one.\n")
        f.write("window.ID_TEXT = " + json.dumps(ID, ensure_ascii=False, indent=0, sort_keys=True) + ";\n")
    # Last, once id.js and every script are final: the links carry their hashes.
    for name, html in out.items():
        with open(os.path.join(SITE, f"{name}.html"), "w") as f:
            f.write(stamp(html))
    print(f"{len(PAGES)} pages, {len(ID)} strings")


if __name__ == "__main__":
    main()
