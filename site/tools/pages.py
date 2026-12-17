#!/usr/bin/env python3
"""Writes the site's HTML pages and the English dictionary from one source.

Every page is plain static HTML with Indonesian text. A marker `[[key::Indonesian::English]]` as the
whole content of an element becomes `data-i18n="key"`, and `attr="{{key::Indonesian::English}}"` does
the same for one attribute. The English side is collected into js/en.js, which site.js swaps in.

    python3 site/tools/pages.py      # from the repository root, after editing this file
"""
import json
import os
import re

SITE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EN = {}

NAV = [
    ("start", "Mulai", "Start"),
    ("controls", "Kontrol", "Controls"),
    ("items", "Item", "Items"),
    ("blocks", "Blok", "Blocks"),
    ("creatures", "Makhluk", "Creatures"),
    ("recipes", "Resep", "Recipes"),
    ("colony", "Koloni", "Colony"),
    ("world", "Dunia", "World"),
]

SEARCH_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>'
THEME_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/></svg>'


def head(page, title_id, title_en, desc_id):
    cur = ' aria-current="page"'
    nav = "\n".join(
        f'      <a href="{p}.html"{cur if p == page else ""}><span>[[nav.{p}::{a}::{b}]]</span></a>' for p, a, b in NAV
    )
    title = "Cavaria" if page == "index" else f"{title_id} · Cavaria"
    EN[f"title.{page}"] = "Cavaria" if page == "index" else f"{title_en} · Cavaria"
    return f"""<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title data-i18n-title="title.{page}">{title}</title>
<meta name="description" content="{desc_id}">
<meta name="theme-color" content="#15111d">
<meta property="og:title" content="Cavaria">
<meta property="og:description" content="{desc_id}">
<meta property="og:image" content="img/logo/social.png">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" type="image/png" sizes="32x32" href="img/logo/icon-32.png">
<link rel="icon" type="image/png" sizes="512x512" href="img/logo/icon-512.png">
<link rel="apple-touch-icon" href="img/logo/icon-256.png">
<link rel="stylesheet" href="css/site.css">
<script>try{{var d=document.documentElement,q=new URLSearchParams(location.search),t=q.get("theme")||localStorage.getItem("theme"),l=q.get("lang")||localStorage.getItem("lang");if(t)d.dataset.theme=t;if(l==="en"){{d.lang="en";d.classList.add("swap")}}}}catch(e){{}}</script>
<script src="js/en.js" defer></script>
<script src="js/site.js" defer></script>
</head>
<body data-page="{page}">
<a class="skip" href="#main">[[skip::Langsung ke isi::Skip to content]]</a>
<header class="top">
  <div class="wrap">
    <a class="brand" href="./" aria-label="Cavaria"><img class="px" src="img/logo/logo@1x.png" alt="Cavaria" height="28"></a>
    <nav class="nav" aria-label="{{nav.label::Menu utama::Main menu}}">
{nav}
    </nav>
    <div class="tools">
      <button class="btn search-btn" type="button" data-search aria-label="{{search.open::Cari di wiki::Search the wiki}}">{SEARCH_SVG}<span>[[search.btn::Cari::Search]]</span><kbd>Ctrl K</kbd></button>
      <button class="btn" type="button" data-lang aria-label="{{lang.switch::Ganti bahasa ke English::Switch language to Indonesian}}">[[lang.other::EN::ID]]</button>
      <button class="btn" type="button" data-theme-toggle aria-label="{{theme.switch::Ganti tema terang atau gelap::Switch light or dark theme}}">{THEME_SVG}</button>
    </div>
  </div>
</header>
"""


FOOT = """<footer>
  <div class="wrap">
    <span><img class="px" src="img/logo/icon-32.png" alt="">Cavaria</span>
    <span>[[foot.data::Semua angka diambil langsung dari data game.::Every number comes straight from the game's data.]]</span>
    <span>[[foot.license::Kode MIT, font OFL.::Code MIT, font OFL.]]</span>
  </div>
</footer>
<dialog class="palette" id="palette" aria-label="{{search.open::Cari di wiki::Search the wiki}}">
  <label class="field">""" + SEARCH_SVG + """<input type="search" autocomplete="off" spellcheck="false" placeholder="{{search.ph::Cari item, blok, makhluk, halaman::Search items, blocks, creatures, pages}}" aria-controls="palette-list"></label>
  <ul id="palette-list" role="listbox"></ul>
  <div class="hint">[[search.hint::↑ ↓ untuk memilih, Enter untuk membuka, Esc untuk menutup::↑ ↓ to choose, Enter to open, Esc to close]]</div>
</dialog>
</body>
</html>
"""


def icon(name, alt=""):
    return f'<img class="px" src="img/icons/{name}.png" alt="{alt}" width="32" height="32" loading="lazy">'


def shot(name, cap_key, cap_id, cap_en, alt_id, alt_en, eager=False):
    lazy = "" if eager else ' loading="lazy"'
    return f"""<figure class="shot lift">
  <picture><source type="image/webp" srcset="img/shots/{name}-600.webp 600w, img/shots/{name}.webp 1200w" sizes="(max-width: 700px) 100vw, 400px"><img src="img/shots/{name}-600.webp" width="600" height="338" alt="{{{{alt.{name}::{alt_id}::{alt_en}}}}}"{lazy} decoding="async"></picture>
  <figcaption>[[{cap_key}::{cap_id}::{cap_en}]]</figcaption>
</figure>"""


def page_head(eyebrow_icon, key, eyebrow_id, eyebrow_en, h1_id, h1_en, lead_id, lead_en):
    return f"""<section class="head wrap">
  <div class="eyebrow">{icon(eyebrow_icon)}<span>[[{key}.eyebrow::{eyebrow_id}::{eyebrow_en}]]</span></div>
  <h1>[[{key}.h1::{h1_id}::{h1_en}]]</h1>
  <p class="lead">[[{key}.lead::{lead_id}::{lead_en}]]</p>
</section>"""


# ---------------------------------------------------------------- pages

INDEX = """
<section class="hero">
  <picture>
    <source type="image/webp" srcset="img/shots/hero-900.webp 900w, img/shots/hero-1600.webp 1600w, img/shots/hero-2400.webp 2400w" sizes="100vw">
    <img src="img/shots/hero-1600.webp" width="1600" height="720" alt="{{alt.hero::Koloni saat senja: rumah dan api Hearth di atas, penambang bekerja di lorong di bawahnya::A colony at dusk: the house and the Hearth on top, miners at work in the tunnels below}}" fetchpriority="high" style="object-position: 60% 40%">
  </picture>
  <div class="wrap">
    <h1><img class="px hero-logo" src="img/logo/logo@2x.png" alt="Cavaria"></h1>
    <p class="lead">[[home.lead::Game sandbox 2D. Gali gunung tanpa ujung bersama para Kin, bangun rumah, dan jaga api Hearth tetap menyala.::A 2D sandbox. Dig an endless mountain with the Kin, build a home, and keep the Hearth burning.]]</p>
    <div class="cta">
      <a class="go" href="start.html">[[home.cta1::Mulai di sini::Start here]]</a>
      <a class="ghost" href="items.html">[[home.cta2::Lihat semua item::Browse every item]]</a>
    </div>
  </div>
</section>
<main id="main">
  <div class="wrap">
    <div class="ideas">
      <div class="card idea lift"><div class="ic">ICON_PICK</div><h3>[[idea1.h::Gali dan bangun::Dig and build]]</h3><p>[[idea1.p::Beliung untuk batu, kapak untuk kayu, sekop untuk tanah. Semua dinding bisa dipanjat.::Picks for stone, axes for wood, shovels for earth. You can climb any wall.]]</p></div>
      <div class="card idea lift"><div class="ic">ICON_KIN</div><h3>[[idea2.h::Pimpin para Kin::Lead the Kin]]</h3><p>[[idea2.p::Beri tugas, tandai galian, bagikan alat. Kamu bisa mengendalikan Kin mana saja.::Give jobs, mark digging, hand out tools. You can steer any one of them.]]</p></div>
      <div class="card idea lift"><div class="ic">ICON_HEARTH</div><h3>[[idea3.h::Jaga Hearth::Keep the Hearth]]</h3><p>[[idea3.p::Masak dan tidur di rumah. Dimmer datang merampok sore hari, Hush datang di malam hari.::Cook and sleep at home. Dimmers raid in the afternoon, the Hush rises at night.]]</p></div>
      <div class="card idea lift"><div class="ic">ICON_BELL</div><h3>[[idea4.h::Turun lebih dalam::Go deeper]]</h3><p>[[idea4.p::Makin dalam, batu makin keras dan bijih makin bagus. Lagu membunyikan lonceng tua yang membuka lapisan berikutnya.::The deeper you go, the harder the stone and the better the ore. Songs ring the old bells that open the next layer.]]</p></div>
    </div>

    <h2>[[home.path.h::Mulai dari mana?::Where to begin]]</h2>
    <div class="path">
      <a class="card lift" href="start.html">ICON_WORKBENCH<span><b>[[path.start::10 menit pertama::The first 10 minutes]]</b><small>[[path.start.s::Langkah demi langkah::Step by step]]</small></span></a>
      <a class="card lift" href="controls.html">ICON_TORCH<span><b>[[path.controls::Kontrol::Controls]]</b><small>[[path.controls.s::Peta tombol::Key map]]</small></span></a>
      <a class="card lift" href="recipes.html">ICON_PLANKS<span><b>[[path.recipes::Resep::Recipes]]</b><small data-count="recipes">&nbsp;</small></span></a>
      <a class="card lift" href="creatures.html">ICON_MOB<span><b>[[path.creatures::Makhluk::Creatures]]</b><small data-count="creatures">&nbsp;</small></span></a>
      <a class="card lift" href="colony.html">ICON_BED<span><b>[[path.colony::Koloni dan Kin::Colony and Kin]]</b><small>[[path.colony.s::Peran, Lantern, serangan::Roles, Lantern, raids]]</small></span></a>
      <a class="card lift" href="world.html">ICON_TREE<span><b>[[path.world::Dunia::World]]</b><small>[[path.world.s::Lapisan, cuaca, malam::Layers, weather, nights]]</small></span></a>
    </div>

    <h2>[[home.shots.h::Dari dalam game::From the game]]</h2>
    <div class="gallery">
SHOTS
    </div>
  </div>
</main>
"""

INDEX = (INDEX.replace("ICON_PICK", icon("i_pick_flint")).replace("ICON_KIN", icon("i_garb_miner"))
         .replace("ICON_HEARTH", icon("t_hearth")).replace("ICON_BELL", icon("t_bell"))
         .replace("ICON_WORKBENCH", icon("i_workbench")).replace("ICON_TORCH", icon("i_torch"))
         .replace("ICON_PLANKS", icon("i_planks")).replace("ICON_MOB", icon("c_woolback"))
         .replace("ICON_BED", icon("i_bed")).replace("ICON_TREE", icon("t_trunk")))
INDEX = INDEX.replace("SHOTS", "\n".join([
    shot("colony", "cap.colony", "Para Kin bekerja di hutan merah", "The Kin at work in the red woods", "Para Kin memasak, menebang dan menggali di bawah rumah", "The Kin cooking, chopping and digging under the house"),
    shot("deep", "cap.deep", "Lampu kepala di kedalaman", "Headlamps in the deep", "Penambang di setiap tingkat sumur tambang, memukul bijih", "Miners at every level of a deep shaft, striking ore"),
    shot("fell", "cap.fell", "Pohon roboh utuh", "Trees fall whole", "Pohon musim gugur yang tinggi sedang roboh", "A tall autumn tree falling"),
    shot("snow", "cap.snow", "Negeri salju", "Snow country", "Pohon pinus roboh di tengah salju", "A pine falling in the snow"),
    shot("raid", "cap.raid", "Serangan malam", "Night raids", "Para Dimmer menyerbu rumah di malam hujan", "Dimmers storming the house on a rainy night"),
    shot("beasts", "cap.beasts", "Melawan monster besar", "Fighting a great beast", "Para Kin melawan Moth Regent di malam hari", "The crew fighting the Moth Regent at night"),
]))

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
     "12 Planks dan 4 Wood. Pilih di hotbar, lalu klik tanah dekat Hearth. Berdiri di dekatnya untuk membuat alat.",
     "12 Planks and 4 Wood. Pick it on the hotbar and click the ground near the Hearth. Stand close to it to make tools."),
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
    (icon("t_hearth"), "hearth", "Hearth", "The Hearth",
     "Api rumahmu. Barang disimpan di Stores. Tekan E di Hearth untuk menenun lagu. Tahan H untuk pulang.",
     "Your home fire. Goods are kept in the Stores. Press E at the Hearth to weave songs. Hold H to go home."),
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
    f"""    <li><div class="pic">{pic}</div><div><h3>[[step.{k}.h::{hi}::{he}]]</h3><p>[[step.{k}.p::{pi}::{pe}]]</p></div></li>"""
    for pic, k, hi, he, pi, pe in START_STEPS) + """
  </ol>
  <h2>[[start.next.h::Setelah itu::After that]]</h2>
  <div class="grid">
    <div class="card"><h3>[[next1.h::Forge::Forge]]</h3><p>[[next1.p::40 Stone, 14 Clay dan 6 Coal di Workbench. Di sini bijih dilebur jadi batangan logam.::40 Stone, 14 Clay and 6 Coal at the Workbench. Ore is smelted into bars here.]]</p></div>
    <div class="card"><h3>[[next2.h::Panggil (Q)::Call (Q)]]</h3><p>[[next2.p::Di bawah tanah, bijih menjawab panggilanmu dan bersinar. Suara juga membangunkan makhluk.::Underground, ore answers your Call and glows. Noise also wakes creatures.]]</p></div>
    <div class="card"><h3>[[next3.h::Almanac (L)::Almanac (L)]]</h3><p>[[next3.p::Wiki di dalam game. Tiap resep juga menunjukkan bahan yang kurang dan asalnya.::The wiki inside the game. Every recipe also shows what is missing and where to get it.]]</p></div>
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
  <h2>[[ctl.plan.h::Mode rencana (B)::Planning mode (B)]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.plan1::<kbd class="k">1</kbd> Gali. Seret di atas tanah atau pohon untuk menandai galian.::<kbd class="k">1</kbd> Dig. Drag over ground or trees to mark them for digging.]]</p></div>
    <div class="card"><p>[[ctl.plan2::<kbd class="k">2</kbd> Bangun. Seret untuk merencanakan blok yang kamu pegang.::<kbd class="k">2</kbd> Build. Drag to plan the block you hold.]]</p></div>
    <div class="card"><p>[[ctl.plan3::<kbd class="k">3</kbd> atau klik kanan lalu seret untuk menghapus tanda.::<kbd class="k">3</kbd> or right-drag to clear marks.]]</p></div>
  </div>
  <h2>[[ctl.lantern.h::Lantern::The Lantern]]</h2>
  <div class="grid">
    <div class="card"><p>[[ctl.lantern1::<kbd class="k">Tab</kbd> Kendalikan Kin berikutnya.::<kbd class="k">Tab</kbd> Steer the next Kin.]]</p></div>
    <div class="card"><p>[[ctl.lantern2::<kbd class="k">Alt</kbd> + klik pada Kin untuk mengendalikannya.::<kbd class="k">Alt</kbd> + click a Kin to steer them.]]</p></div>
  </div>
  <p class="dim" style="margin-top:14px">[[ctl.pause::Panel menghentikan waktu. Mode rencana tidak.::Panels pause the world. Planning does not.]]</p>
</main>
<script src="js/pages.js" defer></script>
"""


def catalog(page, ic, key, eb_id, eb_en, h_id, h_en, lead_id, lead_en):
    return page_head(ic, key, eb_id, eb_en, h_id, h_en, lead_id, lead_en) + f"""
<main id="main" class="wrap" data-catalog="{page}">
  <div class="bar">
    <label class="field">{SEARCH_SVG}<input type="search" id="q" autocomplete="off" spellcheck="false" placeholder="{{{{cat.filter::Saring nama atau bahan::Filter by name or material}}}}"></label>
    <div class="chips" id="chips" role="group" aria-label="{{{{cat.groups::Kelompok::Groups}}}}"></div>
  </div>
  <p class="count" id="count" aria-live="polite"></p>
  <div class="cards" id="cards"></div>
</main>
<dialog id="sheet" aria-labelledby="sheet-title"><div class="sheet" id="sheet-body"></div></dialog>
<script src="js/catalog.js" defer></script>
"""


ITEMS = catalog("items", "i_pick_copper", "items", "Data", "Data", "Item", "Items",
                "Semua item di game, dengan cara mendapatkan dan kegunaannya. Klik kartu untuk detail.",
                "Every item in the game, with how to get it and what it is for. Click a card for details.")
BLOCKS = catalog("blocks", "t_copper", "blocks", "Data", "Data", "Blok", "Blocks",
                 "Tanah, batu, bijih, tanaman dan benda yang bisa kamu temui. Waktu gali dihitung untuk alat dengan power 1.",
                 "Ground, stone, ore, plants and objects you can meet. Dig times are for a tool of power 1.")
CREATURES = catalog("creatures", "c_woolback", "mobs", "Data", "Data", "Makhluk", "Creatures",
                    "Hewan, pencuri, bayangan dan monster besar. Di mana mereka hidup dan apa yang mereka jatuhkan.",
                    "Animals, thieves, shades and great beasts. Where they live and what they drop.")
RECIPES = catalog("recipes", "i_workbench", "recipes", "Data", "Data", "Resep", "Recipes",
                  "Semua resep, dikelompokkan per stasiun. Cari dengan nama hasil atau bahan.",
                  "Every recipe, grouped by station. Search by result or by material.")

COLONY = page_head("i_garb_miner", "colony", "Koloni", "Colony", "Koloni dan Kin", "Colony and Kin",
                   "Kin adalah orang-orangmu. Mereka menggali, membangun, bertani, memasak dan bertarung.",
                   "The Kin are your people. They dig, build, farm, cook and fight.") + """
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{toc::Di halaman ini::On this page}}">
    <a href="#lantern">Lantern</a><a href="#roles">[[toc.roles::Peran dan tugas::Roles and jobs]]</a><a href="#orders">[[toc.orders::Perintah::Orders]]</a><a href="#people">[[toc.people::Anggota baru::Newcomers]]</a><a href="#danger">[[toc.danger::Serangan::Raids]]</a><a href="#clans">[[toc.clans::Klan lain::Other clans]]</a><a href="#songs">[[toc.songs::Lagu dan lonceng::Songs and bells]]</a>
  </nav>

  <h2 id="lantern">Lantern</h2>
  <div class="grid two">
    <div class="card">
      <p>[[lan.p1::Kamu mengendalikan satu Kin: pembawa Lantern. Lentera kecil di pinggangnya menandai siapa yang sedang kamu kendalikan.::You steer one Kin: the Lantern-bearer. A small lantern at the hip marks who you are steering.]]</p>
      <ul class="facts">
        <li><kbd class="k">Tab</kbd><span>[[lan.tab::Pindah ke Kin berikutnya.::Pass to the next Kin.]]</span></li>
        <li><kbd class="k">Alt</kbd><span>[[lan.alt::Alt + klik pada Kin untuk mengendalikannya.::Alt + click a Kin to steer them.]]</span></li>
        <li><kbd class="k">K</kbd><span>[[lan.k::Atau pakai tombol di panel Kin.::Or use the button in the Kin panel.]]</span></li>
      </ul>
    </div>
    <div class="card">
      <ul class="facts">
        <li>ICON_PACK<span>[[lan.f1::Isi tas ikut pindah bersama Lantern.::The pack moves with the Lantern.]]</span></li>
        <li>ICON_PICK<span>[[lan.f2::Kin yang kamu tinggalkan langsung kembali ke tugasnya.::The Kin you leave goes straight back to work.]]</span></li>
        <li>ICON_FOOD<span>[[lan.f3::Pembawa Lantern tetap lapar dan lelah, tapi lebih lambat.::The bearer still gets hungry and tired, but more slowly.]]</span></li>
        <li>ICON_GRAVE<span>[[lan.f4::Jika pembawa Lantern gugur, Lantern pindah ke Kin terdekat yang masih hidup.::If the bearer falls, the Lantern passes to the nearest living Kin.]]</span></li>
      </ul>
    </div>
  </div>

  <h2 id="roles">[[roles.h::Peran dan tugas::Roles and jobs]]</h2>
  <p class="dim">[[roles.p::Di panel Kin (K), tiap Kin punya lima kotak tugas. Klik untuk mengganti prioritas: mati, rendah, normal, tinggi. Peran mengatur semuanya sekaligus.::In the Kin panel (K), each Kin has five job cells. Click to cycle the priority: off, low, normal, high. A role sets them all at once.]]</p>
  <div class="card scroll"><table class="plain" id="roles-table"></table></div>
  <div class="grid jobs" id="jobs" style="margin-top:14px"></div>

  <h2 id="orders">[[orders.h::Perintah::Orders]]</h2>
  <div class="grid">
    <div class="card"><h3>[[o1.h::Tandai pekerjaan::Mark work]]</h3><p>[[o1.p::Tekan B dan seret. Kin dengan tugas Dig atau Build yang mengerjakannya, memakai bahan dari Stores.::Press B and drag. Kin with the Dig or Build job do it, using materials from the Stores.]]</p></div>
    <div class="card"><h3>[[o2.h::Bagikan perlengkapan::Hand out gear]]</h3><p>[[o2.p::Tiap Kin bisa memegang alat, senjata dan pakaian. Pakai tombol "Give what I'm holding" di panel Kin.::Each Kin can hold a tool, a weapon and garb. Use "Give what I'm holding" in the Kin panel.]]</p></div>
    <div class="card"><h3>[[o3.h::Ikuti dan Rally::Follow and Rally]]</h3><p>[[o3.p::Sampai tiga Kin bisa mengikutimu. Rally memanggil semua Kin pulang ke Hearth.::Up to three Kin can follow you. Rally calls everyone home to the Hearth.]]</p></div>
    <div class="card"><h3>[[o4.h::Alasan menganggur::Why someone is idle]]</h3><p>[[o4.p::Panel Kin selalu menunjukkan apa yang sedang dikerjakan tiap Kin, dan kenapa ada yang diam.::The Kin panel always shows what each Kin is doing, and why someone is idle.]]</p></div>
  </div>

  <h2 id="people">[[people.h::Anggota baru dan kebutuhan::Newcomers and needs]]</h2>
  <div class="grid two">
    <div class="card"><h3>[[people.new.h::Anggota baru::Newcomers]]</h3><ul class="facts">
      <li>ICON_BED<span>[[people.n1::Tiga pengembara lewat tiap pagi. Undang satu jika ada tempat tidur kosong dekat Hearth.::Three wanderers pass every morning. Invite one when there is a free bed near the Hearth.]]</span></li>
      <li>ICON_BREAD<span>[[people.n2::Stores harus berisi minimal 15 makanan.::The Stores must hold at least 15 food.]]</span></li>
      <li>ICON_SILK<span>[[people.n3::Kepompong sutra di bawah tanah berisi orang. Tekan E untuk membebaskannya.::Silk cocoons underground hold people. Press E to cut them free.]]</span></li>
      <li>ICON_BELL<span>[[people.n4::Tiap lonceng yang berbunyi memberi ruang untuk dua Kin lagi.::Every bell you ring makes room for two more Kin.]]</span></li>
    </ul></div>
    <div class="card"><h3>[[people.needs.h::Kebutuhan::Needs]]</h3><p>[[people.needs.p::Tiap Kin punya nama, dua sifat, keahlian yang tumbuh, rasa lapar, lelah, semangat, teman dan ingatan. Mereka butuh makanan, tempat tidur di bawah atap dan cahaya.::Each Kin has a name, two traits, skills that grow, hunger, rest, spirits, friends and memories. They need food, a bed under a roof and light.]]</p><p class="dim"><span>[[people.skills::Keahlian::Skills]]</span>: <span id="skills"></span></p></div>
  </div>

  <h2 id="danger">[[danger.h::Serangan::Raids]]</h2>
  <div class="grid two">
    <div class="card"><h3>ICON_DIMMER <span>[[raid.h::Serangan Dimmer::Dimmer raids]]</span></h3><ul>
      <li>[[raid.1::Pertama kali sore Hari ke-2, lalu sekitar tiap 3 hari. Tidak pernah di malam Hush.::First on the afternoon of Day 2, then about every 3 days. Never on a Hush night.]]</li>
      <li>[[raid.2::Mereka lari ke Stores, mengambil sampai seperempat tumpukan, lalu kabur. Satu serangan sekitar dua menit.::They run to the Stores, take up to a quarter of a pile and flee. A raid lasts about two minutes.]]</li>
      <li>[[raid.3::Bunuh pencuri sebelum kabur untuk mendapatkan barangmu lagi.::Kill a thief before it escapes to win back what it carried.]]</li>
      <li>[[raid.4::Madam Snuff memimpin tiap serangan ketiga, mulai dari serangan keempat.::Madam Snuff leads every third raid from the fourth on.]]</li>
      <li>[[raid.5::Mengosongkan Dimmer Warren membuat serangan lebih kecil.::Emptying Dimmer Warrens makes raids smaller.]]</li>
    </ul></div>
    <div class="card"><h3>ICON_HUSH <span>[[tide.h::Hush Tide::Hush Tides]]</span></h3><ul>
      <li>[[tide.1::Pertama di malam ke-3, lalu tiap 4 malam. Gong berbunyi saat senja sebagai tanda.::First on night 3, then every 4 nights. A gong warns you at dusk.]]</li>
      <li>[[tide.2::Hushling dan Muffler datang ke Hearth dan ke siapa saja yang ada di gelap.::Hushlings and Mufflers come for the Hearth and anyone in the dark.]]</li>
      <li>[[tide.3::Hush menyedot warna dan suara. Kin yang bisu tidak bisa bernyanyi.::The Hush drains colour and voice. The muted cannot sing.]]</li>
      <li>[[tide.4::Berkumpul di Hearth dengan cahaya, dinding dan teman. Bertahan sampai fajar.::Gather at the Hearth with light, walls and company. Hold until dawn.]]</li>
    </ul></div>
  </div>
  <div class="card" style="margin-top:14px"><h3>[[def.h::Pertahanan::Defences]]</h3>
    <ul class="facts">
      <li>ICON_TURRET<span>[[def.1::Bolt Post menembak perampok dan monster sendiri, memakai panah dari Stores.::Bolt Posts shoot raiders and beasts by themselves, using arrows from the Stores.]]</span></li>
      <li>ICON_THORNS<span>[[def.2::Spike Trap melukai apa saja yang lewat di atasnya.::Spike Traps hurt whatever walks over them.]]</span></li>
      <li>ICON_BULWARK<span>[[def.3::Blok Bulwark lama dihancurkan perampok. Pintu menahan mereka sebentar.::Bulwark blocks take raiders a long time to break. Doors hold them a while.]]</span></li>
      <li>ICON_HEARTHS<span>[[def.4::Api Hearth membakar perampok yang mendekat, makin kuat untuk tiap Kin yang berdiri di dekatnya.::The Hearth fire burns raiders that come close, harder for each Kin standing by it.]]</span></li>
      <li>ICON_BOW<span>[[def.5::Beri Guard busur atau pedang. Mereka berpatroli dan berdiri di depan.::Give Guards a bow or a blade. They patrol and stand in front.]]</span></li>
    </ul>
  </div>

  <h2 id="clans">[[clans.h::Klan lain::Other clans]]</h2>
  <p class="dim">[[clans.p::Jalan jauh di permukaan ke timur atau barat untuk menemukan Hold klan lain. Mereka barter dengan sistem tally, tanpa uang. Kepercayaan naik dari Stranger ke Known, Friend, lalu Ally. Ally ikut bertarung saat serangan.::Walk far along the surface, east or west, to find the Holds of other clans. They barter by tally, never with money. Trust grows from Stranger to Known, Friend and then Ally. Allies fight beside you in raids.]]</p>
  <div class="grid" id="clans-list"></div>

  <h2 id="songs">[[songs.h::Lagu dan lonceng::Songs and bells]]</h2>
  <div class="grid two">
    <div class="card"><p>[[songs.p1::Kejadian nyata menjadi Deed: rekor kedalaman, penyelamatan, kematian, kecelakaan konyol. Di Hearth (E), tenun sampai tiga Deed menjadi lagu dengan lirik dan melodi.::Real events become Deeds: a depth record, a rescue, a death, a foolish accident. At the Hearth (E), weave up to three Deeds into a song with lyrics and a melody.]]</p>
    <p>[[songs.p2::Lagu memberi kekuatan untukmu dan para Kin. Enam tema: Delving, Valor, Sorrow, Hearth, Wonder dan Mischief.::Songs lend power to you and the Kin. Six themes: Delving, Valor, Sorrow, Hearth, Wonder and Mischief.]]</p></div>
    <div class="card"><p>[[songs.p3::Lonceng tua menunggu di dasar tiap lapisan. Nyanyikan lagu yang cukup kuat dan tahan serangan Hush selama lagu berlangsung. Lonceng berbunyi, lapisan di bawahnya bangun, dan dua Kin lagi bisa tinggal bersamamu.::An old bell waits at the bottom of each layer. Sing a strong enough song and hold off the Hush while it plays. The bell rings, the layer below wakes, and two more Kin can live with you.]]</p></div>
  </div>
</main>
<script src="js/pages.js" defer></script>
"""
for k, v in {
    "ICON_PACK": icon("i_chest" if False else "i_barrel"), "ICON_PICK": icon("i_pick_copper"), "ICON_FOOD": icon("i_bread"),
    "ICON_GRAVE": icon("t_grave"), "ICON_BED": icon("i_bed"), "ICON_BREAD": icon("i_stew"), "ICON_SILK": icon("i_silk"),
    "ICON_BELL": icon("t_bell"), "ICON_DIMMER": icon("c_dimmer"), "ICON_HUSH": icon("c_hushling"),
    "ICON_TURRET": icon("i_turret"), "ICON_THORNS": icon("i_thorns"), "ICON_BULWARK": icon("i_bulwark"),
    "ICON_HEARTHS": icon("t_hearth"), "ICON_BOW": icon("i_bow_wood"),
}.items():
    COLONY = COLONY.replace(k, v)

WORLD = page_head("t_trunk", "world", "Dunia", "World", "Dunia tanpa ujung", "An endless world",
                  "Tanah dibuat dari seed saat kamu menjelajah. Seed yang sama selalu memberi dunia yang sama.",
                  "The land is made from the seed as you travel. The same seed always gives the same world.") + """
<main id="main" class="wrap">
  <nav class="toc" aria-label="{{toc::Di halaman ini::On this page}}">
    <a href="#lands">[[toc.lands::Negeri permukaan::Surface countries]]</a><a href="#layers">[[toc.layers::Lapisan::Layers]]</a><a href="#time">[[toc.time::Hari dan cuaca::Days and weather]]</a><a href="#omens">[[toc.omens::Pertanda::Omens]]</a><a href="#places">[[toc.places::Tempat::Places]]</a><a href="#stir">Stir</a>
  </nav>
  <div class="grid" style="margin-top:20px">
    <div class="card"><h3>[[w.f1.h::Tanpa batas::No edges]]</h3><p>[[w.f1.p::Dunia dibuat per wilayah selebar 200 petak saat kamu berjalan. Ke kiri dan kanan tidak ada ujung.::The world is made in regions 200 tiles wide as you walk. There is no end to the left or right.]]</p></div>
    <div class="card"><h3>[[w.f2.h::800 petak ke bawah::800 tiles down]]</h3><p>[[w.f2.p::Di bawah permukaan ada lima lapisan. Tiap lapisan dipisah batu yang tak bisa dihancurkan, dengan lonceng di atasnya.::Below the surface lie five layers. Each is sealed by unbreakable stone with a bell above it.]]</p></div>
    <div class="card"><h3>[[w.f3.h::Alam yang hidup::A living world]]</h3><p>[[w.f3.p::Air dan lava mengalir. Keduanya bertemu jadi Obsidian. Pasir jatuh. Suara bisa meruntuhkan langit-langit yang rapuh.::Water and lava flow. Where they meet they make Obsidian. Sand falls. Noise can bring down loose ceilings.]]</p></div>
  </div>

  <h2 id="lands">[[lands.h::Negeri permukaan::Surface countries]]</h2>
  <p class="dim">[[lands.p::Empat negeri, masing-masing dengan hewan, cuaca dan monster besarnya sendiri.::Four countries, each with its own animals, weather and great beast.]]</p>
  <div class="gallery four">
LANDS
  </div>

  <h2 id="layers">[[layers.h::Lapisan di bawah tanah::Layers underground]]</h2>
  <p class="dim">[[layers.p::Tiap dunia memilih satu dari dua bioma untuk lapisan kedua, ketiga dan keempat. Tiap lapisan sekitar 136 sampai 152 petak tebalnya.::Each world picks one of two biomes for the second, third and fourth layer. Each layer is about 136 to 152 tiles thick.]]</p>
  <div class="layers" id="layers-list"></div>

  <h2 id="time">[[time.h::Hari, malam dan cuaca::Days, nights and weather]]</h2>
  <div class="grid">
    <div class="card"><h3>[[t1.h::Satu hari 10 menit::A day is 10 minutes]]</h3><p>[[t1.p::Siang untuk menjelajah. Saat senja, pulang, simpan barang, buat alat dan tenun lagu.::Days are for exploring. At dusk, come home, store your finds, craft and weave a song.]]</p></div>
    <div class="card"><h3>[[t2.h::Cuaca::Weather]]</h3><p>[[t2.p::Hujan, badai dengan petir, salju, kabut pasir, kabut dan angin. Petir bisa merobohkan pohon.::Rain, storms with lightning, snow, sand haze, fog and wind. Lightning can fell trees.]]</p></div>
    <div class="card"><h3>[[t3.h::Malam khusus::Special nights]]</h3><p>[[t3.p::Kiln Moon: bulan menyala seperti tungku dan semua yang bergigi keluar. Wickwake: cahaya tua naik dan tidak ada yang berburu.::Kiln Moon: the moon glows like a forge and everything with teeth comes out. Wickwake: old lights rise and nothing hunts.]]</p></div>
    <div class="card"><h3>[[t4.h::Mati dan bangun lagi::Falling and waking]]</h3><p>[[t4.p::Jika jatuh, kamu bangun lagi di Hearth. Barang yang terjatuh menunggu di tempat kamu jatuh.::If you fall, you wake at the Hearth. Your dropped things wait where you fell.]]</p></div>
  </div>

  <h2 id="omens">[[omens.h::Pertanda::Omens]]</h2>
  <p class="dim">[[omens.p::Tiap dunia punya satu pertanda yang mengubah satu aturan.::Every world has one omen that bends a rule.]]</p>
  <div class="grid" id="omens-list"></div>

  <h2 id="places">[[places.h::Tempat::Places]]</h2>
  <div class="grid" id="places-list"></div>

  <h2 id="stir">Stir</h2>
  <div class="card"><p>[[stir.p::Suara di bawah tanah menaikkan bar Stir. Jika tinggi, makhluk datang mencari, dan The Listener berburu lewat suara. Diam saja dan ia akan lewat. Sepi membuat Stir turun.::Noise underground raises the Stir bar. When it is high, things come looking, and The Listener hunts by ear. Stand still and it passes. Quiet lets it settle.]]</p></div>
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
                     "Halaman ini tidak ada. Coba cari dengan Ctrl K, atau kembali ke awal.",
                     "This page does not exist. Try searching with Ctrl K, or go back to the start.") + """
<main id="main" class="wrap"><p><a href="./">[[nf.home::Kembali ke awal::Back to the start]]</a></p></main>
"""

PAGES = {
    "index": ("Cavaria", "Cavaria", "Wiki dan panduan Cavaria, game sandbox 2D tentang menggali, membangun dan para Kin.", INDEX),
    "start": ("Mulai", "Start", "Sepuluh langkah pertama di Cavaria.", START),
    "controls": ("Kontrol", "Controls", "Semua tombol dan mouse di Cavaria.", CONTROLS),
    "items": ("Item", "Items", "Semua item Cavaria, dari data game.", ITEMS),
    "blocks": ("Blok", "Blocks", "Semua blok, bijih dan tanaman Cavaria.", BLOCKS),
    "creatures": ("Makhluk", "Creatures", "Semua makhluk Cavaria.", CREATURES),
    "recipes": ("Resep", "Recipes", "Semua resep Cavaria.", RECIPES),
    "colony": ("Koloni", "Colony", "Kin, peran, Lantern, serangan dan klan.", COLONY),
    "world": ("Dunia", "World", "Dunia tanpa ujung, lapisan, cuaca dan malam.", WORLD),
    "404": ("Tidak ditemukan", "Not found", "Halaman tidak ditemukan.", NOTFOUND),
}

TEXT = re.compile(r"\[\[([\w.-]+)::(.*?)::(.*?)\]\]", re.S)
ATTR = re.compile(r'(<[a-z][^<>]*?)\b([a-z-]+)="\{\{([\w.-]+)::(.*?)::(.*?)\}\}"([^<>]*>)', re.S)
OPEN = re.compile(r"<([a-z0-9]+)([^<>]*)>$")


def render(html):
    # Attributes first: one translated attribute per element.
    while True:
        m = ATTR.search(html)
        if not m:
            break
        pre, attr, key, a, b, post = m.groups()
        EN[key] = b
        html = html[:m.start()] + f'{pre}{attr}="{a}" data-i18n-a="{attr}:{key}"{post}' + html[m.end():]
    out, pos = [], 0
    for m in TEXT.finditer(html):
        key, a, b = m.groups()
        EN[key] = b
        before = html[pos:m.start()]
        tag = OPEN.search(before)
        if not tag or not html[m.end():].startswith("</"):
            raise SystemExit(f"[[{key}]] must be the whole content of an element")
        before = before[:tag.start()] + f"<{tag.group(1)}{tag.group(2)} data-i18n=\"{key}\">"
        out.append(before + a)
        pos = m.end()
    out.append(html[pos:])
    return "".join(out)


def main():
    for name, (tid, ten, desc, body) in PAGES.items():
        html = render(head(name, tid, ten, desc) + body + FOOT)
        for bad in ("—", "–"):
            assert bad not in re.sub(r"<[^>]+>", "", html), f"dash in {name}"
        with open(os.path.join(SITE, f"{name}.html"), "w") as f:
            f.write(html)
    with open(os.path.join(SITE, "js", "en.js"), "w") as f:
        f.write("// English for the static pages. Written by tools/pages.py: edit that file, not this one.\n")
        f.write("window.EN = " + json.dumps(EN, ensure_ascii=False, indent=0, sort_keys=True) + ";\n")
    print(f"{len(PAGES)} pages, {len(EN)} strings")


if __name__ == "__main__":
    main()
