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


def count(name):
    with open(os.path.join(SITE, "data", f"{name}.json")) as f:
        return len(json.load(f))


# page, icon, English, Indonesian, English line, Indonesian line
NAV = [
    ("start", "i_workbench", "Start", "Mulai", "The first 10 minutes", "10 menit pertama"),
    ("controls", "i_torch", "Controls", "Kontrol", "Keys and mouse", "Tombol dan mouse"),
    ("items", "i_pick_copper", "Items", "Item", "Tools, gear, food", "Alat, perlengkapan, makanan"),
    ("blocks", "t_copper", "Blocks", "Blok", "Stone, ore, plants", "Batu, bijih, tanaman"),
    ("creatures", "c_woolback", "Creatures", "Makhluk", "Beasts and thieves", "Hewan dan pencuri"),
    ("recipes", "i_planks", "Recipes", "Resep", "What you can make", "Yang bisa dibuat"),
    ("colony", "i_garb_miner", "Colony", "Koloni", "Kin, jobs, raids", "Kin, tugas, serangan"),
    ("world", "t_trunk", "World", "Dunia", "Layers and nights", "Lapisan dan malam"),
]
GUIDE = ["start", "controls", "colony", "world"]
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


def shot(name, cap_key, cap_id, cap_en, alt_id, alt_en, eager=False):
    return f"""<figure class="shot">
  {pic(name, "(max-width: 700px) 100vw, 400px", name, alt_en, alt_id, eager)}
  <figcaption>[[{cap_key}::{cap_en}::{cap_id}]]</figcaption>
</figure>"""


# The picture behind each page's title.
BANNER = {"start": "colony", "ctl": "fell", "items": "green", "blocks": "deep", "mobs": "beasts", "recipes": "snow",
          "colony": "raid", "world": "dunes", "nf": "deep"}
KICKER = {"start": ("Guide", "Panduan"), "ctl": ("Guide", "Panduan"), "colony": ("Guide", "Panduan"),
          "world": ("Guide", "Panduan"), "nf": ("404", "404")}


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
     "colony", ("Colony and Kin", "Koloni dan Kin")),
    ("raid", "t_hearth", "f.hearth", ("Defend", "Bertahan"), ("Keep your homes safe", "Jaga rumahmu"),
     ("Dimmers come to rob your storerooms and homes. The Hush rises at night. Light, walls and friends keep you safe.",
      "Dimmer datang merampok gudang dan rumahmu. Hush muncul di malam hari. Cahaya, dinding dan teman menjagamu."),
     "colony", ("Raids and defences", "Serangan dan pertahanan")),
    ("deep", "t_seal_shrine", "f.deep", ("Descend", "Turun"), ("Go deeper", "Turun lebih dalam"),
     ("Stone gets harder and ore gets better. Make a seal key, hold its shrine, and open the next layer. There is no bottom.",
      "Batu makin keras dan bijih makin bagus. Buat kunci segel, jaga kuilnya, dan buka lapisan berikutnya. Tidak ada dasarnya."),
     "world", ("Layers and nights", "Lapisan dan malam")),
    ("beasts", "c_thunderhog", "f.beasts", ("Explore", "Jelajahi"), ("A world without end", "Dunia tanpa ujung"),
     ("Green woods, snow, red woods and dunes. Each land has its own animals, weather and great beast.",
      "Hutan hijau, salju, hutan merah dan gurun. Tiap negeri punya hewan, cuaca dan monster besarnya sendiri."),
     "creatures", ("Every creature", "Semua makhluk")),
]

FEAT_ALT = {
    "fell": ("A tall autumn tree falling", "Pohon musim gugur yang tinggi sedang roboh"),
    "colony": ("The Kin cooking, chopping and digging under the house", "Para Kin memasak, menebang dan menggali di bawah rumah"),
    "raid": ("Dimmers storming the house on a rainy night", "Para Dimmer menyerbu rumah di malam hujan"),
    "deep": ("Miners at every level of a deep shaft, striking ore", "Penambang di setiap tingkat sumur tambang, memukul bijih"),
    "beasts": ("The crew fighting the Moth Regent at night", "Para Kin melawan Moth Regent di malam hari"),
}

GALLERY = [
    ("green", "The crew fighting the Thunderhog in the green woods", "Para Kin melawan Thunderhog di hutan hijau", "Green woods", "Hutan hijau"),
    ("snow", "A pine falling in the snow", "Pohon pinus roboh di tengah salju", "Snow country", "Negeri salju"),
    ("dunes", "The Dune Maw rising out of the sand", "Dune Maw muncul dari pasir", "Dunes", "Gurun"),
    ("fell", "A tall autumn tree falling", "Pohon musim gugur yang tinggi sedang roboh", "Red woods", "Hutan merah"),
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
    </ul>
  </div>
  <a class="cue" href="#play" aria-label="{{{{home.down::Scroll down::Gulir ke bawah}}}}">{CHEVRON_SVG}</a>
</section>
<main id="main" class="home">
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
"""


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
     "12 Planks dan 4 Wood. Pilih di hotbar, lalu klik tanah dekat api unggun. Berdiri di dekatnya untuk membuat alat.",
     "12 Planks and 4 Wood. Pick it on the hotbar and click the ground near the campfire. Stand close to it to make tools."),
    (icon("i_pick_wood"), "tools", "Alat pertama", "First tools",
     "Wooden Axe: 5 Planks dan 3 Wood. Wooden Pick: 6 Planks dan 3 Wood. Tangan kosong tidak bisa menggali batu.",
     "Wooden Axe: 5 Planks and 3 Wood. Wooden Pick: 6 Planks and 3 Wood. Bare hands cannot dig stone."),
    (icon("i_pick_flint"), "flint", "Flint Pick", "Flint Pick",
     "14 Stone, 4 Wood dan 4 Fibre di Workbench. Fibre didapat dari rumput tinggi. Bijih tembaga butuh beliung ini atau yang lebih baik.",
     "14 Stone, 4 Wood and 4 Fibre at the Workbench. Fibre comes from tall grass. Copper ore needs this pick or better."),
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
     "Bed: 8 Planks dan 8 Fibre. Malam hari Gloamling berkeliaran di permukaan. Dimmer menyerang mulai sore Hari ke-2. Hush Tide datang malam ke-3.",
     "Bed: 8 Planks and 8 Fibre. At night Gloamlings roam the surface. Dimmers raid from the afternoon of Day 2. The first Hush Tide comes on night 3."),
]

START = page_head("i_workbench", "start", "Panduan", "Guide", "10 menit pertama", "The first 10 minutes",
                  "Sepuluh langkah dari tangan kosong sampai malam pertama.",
                  "Ten steps from bare hands to the first night.") + """
<main id="main" class="wrap">
  <ol class="steps">
""" + "\n".join(
    f"""    <li><div class="pic">{pic}</div><div><h3>[[step.{k}.h::{he}::{hi}]]</h3><p>[[step.{k}.p::{pe}::{pi}]]</p></div></li>"""
    for pic, k, hi, he, pi, pe in START_STEPS) + """
  </ol>
  <h2>[[start.next.h::After that::Setelah itu]]</h2>
  <div class="grid">
    <div class="card"><h3>[[next1.h::Forge::Forge]]</h3><p>[[next1.p::40 Stone, 14 Clay and 6 Coal at the Workbench. Ore is smelted into bars here.::40 Stone, 14 Clay dan 6 Coal di Workbench. Di sini bijih dilebur jadi batangan logam.]]</p></div>
    <div class="card"><h3>[[next2.h::Call (Q)::Panggil (Q)]]</h3><p>[[next2.p::Underground, ore answers your Call and glows. Noise also wakes creatures.::Di bawah tanah, bijih menjawab panggilanmu dan bersinar. Suara juga membangunkan makhluk.]]</p></div>
    <div class="card"><h3>[[next3.h::Almanac (L)::Almanac (L)]]</h3><p>[[next3.p::The wiki inside the game. Every recipe also shows what is missing and where to get it.::Wiki di dalam game. Tiap resep juga menunjukkan bahan yang kurang dan asalnya.]]</p></div>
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
  <h2>[[ctl.lantern.h::The Lantern::Lantern]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.lantern1::<kbd class="k">Tab</kbd> Steer the next Kin.::<kbd class="k">Tab</kbd> Kendalikan Kin berikutnya.]]</p></div>
    <div class="card"><p>[[ctl.lantern2::<kbd class="k">Alt</kbd> + click a Kin to steer them.::<kbd class="k">Alt</kbd> + klik pada Kin untuk mengendalikannya.]]</p></div>
  </div>
  <p class="dim" style="margin-top:14px">[[ctl.pause::Panels pause the world. Planning does not.::Panel menghentikan waktu. Mode rencana tidak.]]</p>
</main>
<script src="js/pages.js" defer></script>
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

COLONY = page_head("i_garb_miner", "colony", "Koloni", "Colony", "Koloni dan Kin", "Colony and Kin",
                   "Kin adalah orang-orangmu. Mereka menggali, membangun, bertani, memasak dan bertarung.",
                   "The Kin are your people. They dig, build, farm, cook and fight.") + """
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{toc::On this page::Di halaman ini}}">
    <a href="#lantern">Lantern</a><a href="#roles">[[toc.roles::Roles and jobs::Peran dan tugas]]</a><a href="#orders">[[toc.orders::Orders::Perintah]]</a><a href="#people">[[toc.people::Newcomers::Anggota baru]]</a><a href="#life">[[toc.life::Daily life::Kehidupan]]</a><a href="#danger">[[toc.danger::Raids::Serangan]]</a><a href="#clans">[[toc.clans::Other clans::Klan lain]]</a><a href="#homes">[[toc.homes::Homes and renown::Rumah dan renown]]</a>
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
    <div class="card"><h3>[[o2.h::Hand out gear::Bagikan perlengkapan]]</h3><p>[[o2.p::Each Kin can hold a tool, a weapon and garb. Use "Give what I'm holding" in the Kin panel.::Tiap Kin bisa memegang alat, senjata dan pakaian. Pakai tombol "Give what I'm holding" di panel Kin.]]</p></div>
    <div class="card"><h3>[[o3.h::Follow and Rally::Ikuti dan Rally]]</h3><p>[[o3.p::Up to three Kin can follow you. Rally calls everyone home.::Sampai tiga Kin bisa mengikutimu. Rally memanggil semua Kin pulang.]]</p></div>
    <div class="card"><h3>[[o4.h::Why someone is idle::Alasan menganggur]]</h3><p>[[o4.p::The Kin panel always shows what each Kin is doing, and why someone is idle.::Panel Kin selalu menunjukkan apa yang sedang dikerjakan tiap Kin, dan kenapa ada yang diam.]]</p></div>
    <div class="card"><h3>[[o5.h::Rooms of their own::Ruangan buatan sendiri]]</h3><p>[[o5.p::When beds are missing, the Kin build or dig simple rooms near home, then a storeroom, a kitchen and a workshop. Their plans look like your marks. Clear one and they stop.::Saat tempat tidur kurang, Kin membangun atau menggali ruangan sederhana di dekat rumah, lalu gudang, dapur dan bengkel. Rencana mereka tampak seperti tandamu. Hapus satu dan mereka berhenti.]]</p></div>
    <div class="card"><h3>[[o6.h::Expeditions::Ekspedisi]]</h3><p>[[o6.p::With five Kin and enough food and torches, two or three go out on a quiet morning and bring back ore and news. They never pass a closed seal. Rally calls them home.::Dengan lima Kin serta makanan dan obor yang cukup, dua atau tiga orang berangkat di pagi yang tenang dan pulang membawa bijih dan kabar. Mereka tidak pernah melewati segel yang tertutup. Rally memanggil mereka pulang.]]</p></div>
    <div class="card"><h3>[[o7.h::You decide::Kamu yang menentukan]]</h3><p>[[o7.p::Your marks and orders always come first. In the Colony panel (T), under Plans, you can switch building and expeditions off.::Tanda dan perintahmu selalu didahulukan. Di panel Koloni (T), bagian Plans, kamu bisa mematikan pembangunan dan ekspedisi.]]</p></div>
  </div>

  <h2 id="people">[[people.h::Newcomers and needs::Anggota baru dan kebutuhan]]</h2>
  <div class="grid two">
    <div class="card"><h3>[[people.new.h::Newcomers::Anggota baru]]</h3><ul class="facts">
      <li>ICON_SEAL<span>[[people.n1::Each level of renown brings someone new.::Tiap level renown membawa satu orang baru.]]</span></li>
      <li>ICON_BED<span>[[people.n2::They only come when a bed in a room is free.::Mereka hanya datang jika ada tempat tidur kosong di dalam ruangan.]]</span></li>
      <li>ICON_SILK<span>[[people.n3::Silk cocoons underground hold people. Press E to cut them free.::Kepompong sutra di bawah tanah berisi orang. Tekan E untuk membebaskannya.]]</span></li>
    </ul></div>
    <div class="card"><h3>[[people.needs.h::Needs::Kebutuhan]]</h3><p>[[people.needs.p::Each Kin has a name, two traits, skills that grow, hunger, rest, spirits, friends and memories. They need food, a bed in a room and light.::Tiap Kin punya nama, dua sifat, keahlian yang tumbuh, rasa lapar, lelah, semangat, teman dan ingatan. Mereka butuh makanan, tempat tidur di dalam ruangan dan cahaya.]]</p><p class="dim"><span>[[people.skills::Skills::Keahlian]]</span>: <span id="skills"></span></p></div>
  </div>

  <h2 id="life">[[life.h::Daily life::Kehidupan sehari-hari]]</h2>
  <div class="grid">
    <div class="card"><h3>[[life.body.h::Bodies::Tubuh]]</h3><p>[[life.body.p::Each Kin has their own strength, stamina and health. Use trains them. Tired Kin slow down, yawn and stumble until they sleep.::Tiap Kin punya kekuatan, stamina dan kesehatan sendiri. Semuanya terlatih jika dipakai. Kin yang lelah melambat, menguap dan tersandung sampai mereka tidur.]]</p></div>
    <div class="card"><h3>[[life.ill.h::Illness::Sakit]]</h3><p>[[life.ill.p::Cold, bad food, spores, old wounds, the Hush and lost sleep can make them ill. A warm bed, tea or soup and a friend nearby mend it. Only long neglect can kill.::Dingin, makanan buruk, spora, luka lama, Hush dan kurang tidur bisa membuat mereka sakit. Tempat tidur hangat, teh atau sup dan teman di dekatnya menyembuhkan. Hanya yang lama dibiarkan yang bisa mati.]]</p></div>
    <div class="card"><h3>[[life.feel.h::Friends and quarrels::Teman dan pertengkaran]]</h3><p>[[life.feel.p::They remember kindness and sharp words. They quarrel, sulk and make up. Stand between two of them and press E to help.::Mereka ingat kebaikan dan kata-kata tajam. Mereka bertengkar, merajuk, lalu berbaikan. Berdiri di antara keduanya dan tekan E untuk membantu.]]</p></div>
    <div class="card"><h3>[[life.ask.h::Requests::Permintaan]]</h3><p>[[life.ask.p::A Kin may come to you for food, a walk, a race or a better bed. Press E to agree or X for not now. They remember your answer.::Kin bisa datang meminta makanan, jalan-jalan, balapan atau tempat tidur yang lebih baik. Tekan E untuk setuju atau X untuk nanti saja. Mereka ingat jawabanmu.]]</p></div>
    <div class="card"><h3>[[life.fish.h::Fishing::Memancing]]</h3><p>[[life.fish.p::Big fish fight back. Hold the mouse to reel, ease off before the line turns red, and lean with A and D. No two big fish fight the same way.::Ikan besar melawan. Tahan mouse untuk menggulung, lepas sebelum senar memerah, dan condongkan joran dengan A dan D. Tidak ada dua ikan besar yang melawan dengan cara yang sama.]]</p></div>
    <div class="card"><h3>[[life.death.h::Saying goodbye::Perpisahan]]</h3><p>[[life.death.p::When a Kin dies, a white light rises and goes back to the land. A stone stays with their name, their story and what they carried.::Saat seorang Kin mati, cahaya putih naik lalu kembali ke alam. Sebuah batu tinggal dengan nama, kisah dan barang bawaannya.]]</p></div>
  </div>

  <h2 id="danger">[[danger.h::Raids::Serangan]]</h2>
  <div class="grid two">
    <div class="card"><h3>ICON_DIMMER <span>[[raid.h::Dimmer raids::Serangan Dimmer]]</span></h3><ul>
      <li>[[raid.1::First on the afternoon of Day 2, then about every 3 days. Never on a Hush night.::Pertama kali sore Hari ke-2, lalu sekitar tiap 3 hari. Tidak pernah di malam Hush.]]</li>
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
  <div class="card" style="margin-top:14px"><h3>[[def.h::Defences::Pertahanan]]</h3>
    <ul class="facts">
      <li>ICON_TURRET<span>[[def.1::Bolt Posts shoot raiders and beasts by themselves, using arrows from the Stores.::Bolt Post menembak perampok dan monster sendiri, memakai panah dari Stores.]]</span></li>
      <li>ICON_THORNS<span>[[def.2::Spike Traps hurt whatever walks over them.::Spike Trap melukai apa saja yang lewat di atasnya.]]</span></li>
      <li>ICON_BULWARK<span>[[def.3::Bulwark blocks take raiders a long time to break. Doors hold them a while.::Blok Bulwark lama dihancurkan perampok. Pintu menahan mereka sebentar.]]</span></li>
      <li>ICON_HEARTHS<span>[[def.4::The first campfire burns raiders that come close, harder for each Kin standing by it.::Api unggun pertama membakar perampok yang mendekat, makin kuat untuk tiap Kin yang berdiri di dekatnya.]]</span></li>
      <li>ICON_BOW<span>[[def.5::Give Guards a bow or a blade. They work near home and stand in front when danger comes.::Beri Guard busur atau pedang. Mereka bekerja dekat rumah dan berdiri di depan saat bahaya datang.]]</span></li>
    </ul>
  </div>

  <h2 id="clans">[[clans.h::Other clans::Klan lain]]</h2>
  <p class="dim">[[clans.p::Walk far along the surface, east or west, to find the Holds of other clans. They barter by tally, never with money. Trust grows from Stranger to Known, Friend and then Ally. Allies fight beside you in raids.::Jalan jauh di permukaan ke timur atau barat untuk menemukan Hold klan lain. Mereka barter dengan sistem tally, tanpa uang. Kepercayaan naik dari Stranger ke Known, Friend, lalu Ally. Ally ikut bertarung saat serangan.]]</p>
  <div class="grid" id="clans-list"></div>

  <h2 id="homes">[[homes.h::Homes and renown::Rumah dan renown]]</h2>
  <div class="grid two">
    <div class="card"><h3>[[homes.rooms.h::Rooms anywhere::Ruangan di mana saja]]</h3><p>[[homes.p1::Close in a space with walls, floor and roof, give it a door, ladder or platform and a light, and it becomes a room. It works on the hill or deep underground.::Tutup sebuah ruang dengan dinding, lantai dan atap, beri pintu, tangga atau platform dan cahaya, maka jadilah ruangan. Bisa di bukit atau jauh di bawah tanah.]]</p>
    <p>[[homes.p2::Furniture names the room: a bed makes a Bedroom, a Store Chest a Storeroom, a Workbench a Workshop. Bigger, brighter and nicer rooms help more. Press B to see them.::Perabot menentukan jenis ruangan: tempat tidur jadi Kamar, Store Chest jadi Gudang, Workbench jadi Bengkel. Ruangan yang lebih besar, terang dan bagus lebih membantu. Tekan B untuk melihatnya.]]</p>
    <p>[[homes.p3::Each Kin makes a bed in a room their home. They put things away and eat at the nearest storeroom, so Kin who live deep work deep.::Tiap Kin menjadikan tempat tidur di ruangan sebagai rumahnya. Mereka menyimpan barang dan makan di gudang terdekat, jadi Kin yang tinggal di dalam bekerja di dalam.]]</p></div>
    <div class="card"><h3>[[homes.renown.h::Renown and seals::Renown dan segel]]</h3><p>[[homes.p4::Goals bring renown. Each level brings a newcomer, room for one more Kin and a choice of three perks. Press T for the Colony panel.::Tujuan memberi renown. Tiap level membawa satu pendatang baru, tempat untuk satu Kin lagi dan pilihan tiga perk. Tekan T untuk panel Koloni.]]</p>
    <p>[[homes.p6::A perk taken again goes up a rank. Goals and levels never run out. When the colony is as big as it can be, a level brings goods instead.::Perk yang diambil lagi naik satu tingkat. Tujuan dan level tidak pernah habis. Saat koloni sudah sebesar mungkin, level membawa barang.]]</p>
    <p>[[homes.p5::Each layer is shut by a seal. Make its key at the Forge, set it in the shrine and hold the shrine against the Hush. The seal breaks and the layer below opens. Under the last one lies the Below, which never ends.::Tiap lapisan ditutup segel. Buat kuncinya di Forge, pasang di kuil, lalu jaga kuil dari Hush. Segel pecah dan lapisan di bawahnya terbuka. Di bawah yang terakhir ada the Below, yang tidak pernah berakhir.]]</p></div>
  </div>
</main>
<script src="js/pages.js" defer></script>
"""
for k, v in {
    "ICON_PACK": icon("i_chest" if False else "i_barrel"), "ICON_PICK": icon("i_pick_copper"), "ICON_FOOD": icon("i_bread"),
    "ICON_GRAVE": icon("t_grave"), "ICON_BED": icon("i_bed"), "ICON_BREAD": icon("i_stew"), "ICON_SILK": icon("i_silk"),
    "ICON_SEAL": icon("t_seal_shrine"), "ICON_DIMMER": icon("c_dimmer"), "ICON_HUSH": icon("c_hushling"),
    "ICON_TURRET": icon("i_turret"), "ICON_THORNS": icon("i_thorns"), "ICON_BULWARK": icon("i_bulwark"),
    "ICON_HEARTHS": icon("t_hearth"), "ICON_BOW": icon("i_bow_wood"),
}.items():
    COLONY = COLONY.replace(k, v)

WORLD = page_head("t_trunk", "world", "Dunia", "World", "Dunia tanpa ujung", "An endless world",
                  "Tanah dibuat dari seed saat kamu menjelajah. Seed yang sama selalu memberi dunia yang sama.",
                  "The land is made from the seed as you travel. The same seed always gives the same world.") + """
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{toc::On this page::Di halaman ini}}">
    <a href="#lands">[[toc.lands::Surface countries::Negeri permukaan]]</a><a href="#layers">[[toc.layers::Layers::Lapisan]]</a><a href="#below">The Below</a><a href="#time">[[toc.time::Days and weather::Hari dan cuaca]]</a><a href="#omens">[[toc.omens::Omens::Pertanda]]</a><a href="#places">[[toc.places::Places::Tempat]]</a><a href="#stir">Stir</a>
  </nav>
  <div class="grid" style="margin-top:20px">
    <div class="card"><h3>[[w.f1.h::No edges::Tanpa batas]]</h3><p>[[w.f1.p::The world is made in regions 200 tiles wide as you walk. There is no end to the left or right. Far lands bring heath, fens, high peaks and ash fields, stronger creatures and better finds.::Dunia dibuat per wilayah selebar 200 petak saat kamu berjalan. Ke kiri dan kanan tidak ada ujung. Negeri yang jauh punya padang heath, rawa, puncak tinggi dan padang abu, makhluk lebih kuat dan temuan lebih baik.]]</p></div>
    <div class="card"><h3>[[w.f2.h::No bottom::Tanpa dasar]]</h3><p>[[w.f2.p::Below the surface lie five sealed layers. Under the last one the Below opens, and it never ends.::Di bawah permukaan ada lima lapisan bersegel. Di bawah lapisan terakhir terbuka the Below, dan ia tidak pernah berakhir.]]</p></div>
    <div class="card"><h3>[[w.f3.h::A living world::Alam yang hidup]]</h3><p>[[w.f3.p::Water and lava flow. Where they meet they make Obsidian. Sand falls. Noise can bring down loose ceilings.::Air dan lava mengalir. Keduanya bertemu jadi Obsidian. Pasir jatuh. Suara bisa meruntuhkan langit-langit yang rapuh.]]</p></div>
  </div>

  <h2 id="lands">[[lands.h::Surface countries::Negeri permukaan]]</h2>
  <p class="dim">[[lands.p::Home lies in one of these. Walk far enough and you will also cross heath, fens, high peaks and ash fields.::Rumahmu ada di salah satunya. Berjalanlah cukup jauh dan kamu juga akan melewati padang heath, rawa, puncak tinggi dan padang abu.]]</p>
  <div class="gallery four">
LANDS
  </div>

  <h2 id="layers">[[layers.h::Layers underground::Lapisan di bawah tanah]]</h2>
  <p class="dim">[[layers.p::Each world picks the biomes of its layers, and far from home they change. Each layer is about 260 to 400 tiles thick, and deeper ones are thicker.::Tiap dunia memilih bioma lapisannya, dan jauh dari rumah biomanya berganti. Tiap lapisan sekitar 260 sampai 400 petak tebalnya, makin dalam makin tebal.]]</p>
  <div class="layers" id="layers-list"></div>

  <h2 id="below">The Below</h2>
  <div class="grid">
    <div class="card"><h3>[[below.a.h::One stratum after another::Strata demi strata]]</h3><p>[[below.a.p::Under the last seal the ground goes on for ever. Each stratum has its own name, stone, ore and creatures, and one or two rules of its own.::Di bawah segel terakhir tanah berlanjut tanpa akhir. Tiap strata punya nama, batu, bijih dan makhluk sendiri, serta satu atau dua aturan sendiri.]]</p></div>
    <div class="card"><h3>[[below.b.h::Gates::Gerbang]]</h3><p>[[below.b.p::Every fourth stratum ends at a gate. Make its key from what the strata above hold and beat its Warden. No two Wardens fight alike.::Tiap strata keempat berakhir di gerbang. Buat kuncinya dari isi strata di atasnya dan kalahkan Warden penjaganya. Tidak ada dua Warden yang bertarung sama.]]</p></div>
    <div class="card"><h3>[[below.c.h::Tempering::Tempa]]</h3><p>[[below.c.p::Harkstone is found only here. At the Forge it makes a tool, weapon or garb better, step after step, without limit.::Harkstone hanya ada di sini. Di Forge ia membuat alat, senjata atau pakaian makin baik, setapak demi setapak, tanpa batas.]]</p></div>
    <div class="card"><h3>[[below.d.h::Nothing ends the world::Tidak ada yang mengakhiri dunia]]</h3><p>[[below.d.p::Creatures grow stronger with depth, and so can you. If everyone falls, a wanderer finds the fire and takes up the Lantern.::Makhluk makin kuat di kedalaman, dan kamu juga bisa. Jika semua gugur, seorang pengembara menemukan api itu dan mengangkat Lantern.]]</p></div>
  </div>
  <p class="dim">[[below.twists::The rules a stratum may have::Aturan yang bisa dimiliki sebuah strata]]</p>
  <div class="grid" id="twists-list"></div>

  <h2 id="time">[[time.h::Days, nights and weather::Hari, malam dan cuaca]]</h2>
  <div class="grid">
    <div class="card"><h3>[[t1.h::A day is 10 minutes::Satu hari 10 menit]]</h3><p>[[t1.p::Days are for exploring. At dusk, come home, store your finds and craft.::Siang untuk menjelajah. Saat senja, pulang, simpan barang dan buat alat.]]</p></div>
    <div class="card"><h3>[[t2.h::Weather::Cuaca]]</h3><p>[[t2.p::Rain, storms with lightning, snow, sand haze, fog and wind. Lightning can fell trees.::Hujan, badai dengan petir, salju, kabut pasir, kabut dan angin. Petir bisa merobohkan pohon.]]</p></div>
    <div class="card"><h3>[[t3.h::Special nights::Malam khusus]]</h3><p>[[t3.p::Kiln Moon: the moon glows like a forge and everything with teeth comes out. Wickwake: old lights rise and nothing hunts.::Kiln Moon: bulan menyala seperti tungku dan semua yang bergigi keluar. Wickwake: cahaya tua naik dan tidak ada yang berburu.]]</p></div>
    <div class="card"><h3>[[t4.h::Falling and waking::Mati dan bangun lagi]]</h3><p>[[t4.p::If you fall, you wake in your own bed, or at the nearest campfire. Your dropped things wait where you fell.::Jika jatuh, kamu bangun lagi di tempat tidurmu, atau di api unggun terdekat. Barang yang terjatuh menunggu di tempat kamu jatuh.]]</p></div>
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
WORLD = WORLD.replace("LANDS", "\n".join([
    shot("green", "cap.green", "Hutan hijau", "Green woods", "Para Kin melawan Thunderhog di hutan hijau", "The crew fighting the Thunderhog in the green woods"),
    shot("snow", "cap.snow2", "Padang salju", "Snowfields", "Pohon pinus roboh di tengah salju", "A pine falling in the snow"),
    shot("fell", "cap.red", "Hutan merah", "Red woods", "Pohon musim gugur yang tinggi sedang roboh", "A tall autumn tree falling"),
    shot("dunes", "cap.dunes", "Gurun", "Dunes", "Dune Maw muncul dari pasir", "The Dune Maw rising out of the sand"),
]))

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
    "items": ("Items", "Item", "Every item in Cavaria, with how to get it and what it is for.", ITEMS),
    "blocks": ("Blocks", "Blok", "Every block, ore and plant in Cavaria.", BLOCKS),
    "creatures": ("Creatures", "Makhluk", "Every creature in Cavaria, where it lives and what it drops.", CREATURES),
    "recipes": ("Recipes", "Resep", "Every recipe in Cavaria, by station.", RECIPES),
    "colony": ("Colony", "Koloni", "The Kin, their jobs, the Lantern, raids and other clans.", COLONY),
    "world": ("World", "Dunia", "The endless world: layers, weather, nights and places.", WORLD),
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
