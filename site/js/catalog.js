// Items, blocks, creatures and recipes: cards drawn from the JSON the game exports.
(() => {
  const main = document.querySelector("[data-catalog]");
  if (!main) return;
  const kind = main.dataset.catalog;
  const $ = (s) => document.querySelector(s);
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const fold = (s) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
  const num = (n) => (Math.round(n * 100) / 100).toLocaleString(lang() === "en" ? "en" : "id");

  // ---- Words, in both languages. Game nouns stay as they are in the game.
  const W = {
    all: ["Semua", "All"],
    tools: ["Alat", "Tools"], weapons: ["Senjata", "Weapons"], armour: ["Pakaian", "Garb"], building: ["Bangunan", "Building"],
    furniture: ["Perabot", "Furniture"], light: ["Cahaya", "Light"], food: ["Makanan", "Food"], charms: ["Jimat", "Charms"],
    stations: ["Stasiun", "Stations"], fishing: ["Memancing", "Fishing"], materials: ["Bahan", "Materials"],
    block: ["Blok", "Blocks"], ore: ["Bijih", "Ore"], plant: ["Tanaman", "Plants"], object: ["Benda", "Objects"],
    wild: ["Liar", "Wild"], boss: ["Monster besar", "Great beasts"], raid: ["Dimmer", "Dimmers"], dark: ["Hush", "Hush"],
    hand: ["tangan kosong", "bare hands"], pick: ["beliung", "a pick"], axe: ["kapak", "an axe"], shovel: ["sekop", "a shovel"],
    power: ["Power", "Power"], tier: ["Tier", "Tier"], dmg: ["Serangan", "Damage"], rate: ["Ayunan per detik", "Swings a second"],
    armor: ["Zirah", "Armour"], heal: ["Memulihkan", "Heals"], nourish: ["Mengenyangkan", "Feeds"], lureP: ["Kekuatan umpan", "Lure"],
    hp: ["Nyawa", "Health"], speed: ["Kecepatan", "Speed"], hear: ["Jarak dengar", "Hearing"], hard: ["Detik gali", "Seconds to dig"],
    stack: ["Tumpukan", "Stack"], drops: ["Menjatuhkan", "Drops"], get: ["Cara mendapat", "How to get"], uses: ["Dipakai untuk", "Used for"],
    made: ["Resep", "Recipe"], lives: ["Tempat dan waktu", "Where and when"], temper: ["Sifat", "Temper"], gives: ["Memberi", "Gives"],
    found: ["Ditemukan di", "Found in"], dropsby: ["Dijatuhkan oleh", "Dropped by"], tradeby: ["Dibeli dari klan", "Traded from"],
    day: ["siang hari", "by day"], night: ["malam hari", "at night"], close: ["Tutup", "Close"],
    shown: ["ditampilkan", "shown"], none: ["Tidak ada yang cocok.", "Nothing matches."], light_on: ["Memancarkan cahaya", "Gives light"],
    loose: ["Jatuh jika tidak ditopang", "Falls when unsupported"], climb: ["Bisa dipanjat", "Climbable"],
    lava: ["Tahan lava", "Lava-proof"], ammo: ["Butuh panah", "Needs arrows"], burn: ["Membakar", "Burns"],
    unbreak: ["Tidak bisa dihancurkan", "Cannot be broken"], with: ["dengan", "with"], or_hand: ["tangan bisa, lambat", "hands work, slowly"],
  };
  const w = (k) => (W[k] || [k, k])[lang() === "en" ? 1 : 0];
  const CLIMATE = [["hutan hijau", "green woods"], ["padang salju", "snowfields"], ["hutan merah", "red woods"], ["gurun", "dunes"], ["padang heath", "heath"], ["rawa", "fens"], ["puncak tinggi", "high peaks"], ["padang abu", "ash fields"]];
  const TEMPER = {
    calm: ["Jinak. Sumber daging dan kulit.", "Peaceful. Food and hide."],
    boar: ["Jinak sampai dipukul. Lalu menyeruduk.", "Peaceful until struck. Then it charges."],
    thief: ["Pencuri. Merampok Stores lalu kabur.", "A thief. Robs the Stores and runs."],
    hush: ["Menyedot warna dan suara. Benci cahaya.", "Drains colour and voice. Hates light."],
    listener: ["Berburu lewat suara. Diam saja.", "Hunts by ear. Stand still."],
    giant: ["Monster besar. Bawa teman.", "A great beast. Bring friends."],
    caster: ["Ganas. Menyerang dari jauh.", "Hostile. Casts from a distance."],
    swim: ["Hidup di air.", "Lives in water."],
    ghost: ["Ganas. Menembus dinding.", "Hostile. Passes through walls."],
    tether: ["Menggantung di langit-langit dan menarikmu naik. Pukul untuk memutus benangnya.", "Hangs from the ceiling and reels you in. Hit it to cut the thread."],
    shell: ["Kebal saat tertutup. Pukul setelah ia menerjang.", "Nothing hurts it while it is shut. Strike after it lunges."],
    lurk: ["Terlihat seperti bagian dari tanah sampai kamu dekat.", "Looks like part of the land until you are close."],
    cutpurse: ["Mengambil isi tasmu lalu lari. Tangkap untuk mendapatkannya kembali.", "Takes from your pack and runs. Catch it to get everything back."],
    trail: ["Berjalan di jejakmu, sedikit lebih lambat. Terus bergerak.", "Walks where you walked, a little later. Keep moving."],
    burrow: ["Bergerak di dalam batu dan muncul dari bawah kakimu. Setelah itu ia kelelahan.", "Moves through rock and comes up under you. Then it lies winded."],
    guide: ["Jinak. Ikuti ke tempat yang belum ditemukan siapa pun.", "Peaceful. Follow it to something nobody has found."],
    sleeper: ["Tidur sampai ada suara keras. Diamlah, atau bersiaplah.", "Asleep until something is loud. Be quiet, or be ready."],
    hostile: ["Ganas.", "Hostile."],
  };
  const COMES = {
    raid: ["Datang bersama serangan Dimmer", "Comes with Dimmer raids"],
    tide: ["Datang saat Hush Tide", "Comes with Hush Tides"],
    stir: ["Datang saat Stir tinggi", "Comes when the Stir runs high"],
    seal: ["Menjaga kuil segel", "Guards a seal shrine"],
    deep: ["Di suatu tempat yang dalam", "Somewhere deep"],
  };
  const CHARM = {
    Leap: ["Lompat lebih tinggi", "Higher jumps"], DoubleJump: ["Satu lompatan lagi di udara", "One extra jump in the air"],
    Dash: ["Tekan A atau D dua kali, atau Shift, untuk melesat", "Double-tap A or D, or press Shift, to dash"],
    Glide: ["Tahan lompat untuk melayang turun", "Hold jump to glide down"], Quiet: ["Suaramu separuh: Stir naik lebih lambat", "Your noise ×0.5: the Stir rises slower"],
    Lamp: ["Cahaya lebih terang di sekitarmu", "A brighter light around you"], Gills: ["Napas jauh lebih lama di air", "Breath lasts far longer under water"],
    LavaWard: ["Luka dari lava jauh berkurang", "Much less harm from lava"], Magnet: ["Mengambil barang dari 9 petak, bukan 3", "Picks things up from 9 tiles instead of 3"],
    Echo: ["Call (Q) menjangkau 11 petak lebih jauh", "Your Call (Q) reaches 11 tiles further"], Vigor: ["+40 nyawa", "+40 health"],
    Luck: ["Temuan lebih baik di peti dan dari monster", "Better finds in chests and from beasts"], Delver: ["Semua alat menggali 20% lebih cepat", "Every tool digs and chops 20% faster"],
    Feather: ["Jatuh hanya sepertiga sakitnya", "Falls do a third of the harm"], Bramble: ["Yang memukulmu ikut terluka", "Whatever hits you is hurt back"],
    Angler: ["Ikan menggigit lebih cepat, dan yang langka", "Fish bite sooner, and rarer ones"], Mason: ["Pasang blok 5 petak lebih jauh", "Place blocks 5 tiles further away"],
    Crit: ["Satu dari enam pukulan berlipat dua", "One hit in six does double damage"],
  };
  const BUFF = {
    Might: ["Might: pukulan lebih keras", "Might: harder blows"], Stout: ["Stout: kulit lebih tebal", "Stout: tougher skin"],
    Swift: ["Swift: kaki lebih cepat", "Swift: faster feet"], Depth: ["Depth: napas lebih panjang", "Depth: longer breath"],
    Glow: ["Glow: cahaya lebih terang", "Glow: brighter light"], Sight: ["Sight: bijih di dekatmu berkilau menembus batu", "Sight: ore nearby glitters through the stone"],
  };
  const POT = {
    Bomb: ["Dilempar. Meledak dan menggali cepat. Sangat berisik.", "Thrown. Blasts and digs fast. Very loud."],
    Glow: ["Dilempar. Menempel dan bersinar.", "Thrown. Sticks where it lands and shines."],
    Decoy: ["Dilempar. Pecah dengan ribut di tempat lain.", "Thrown. Breaks with a racket somewhere else."],
    Fire: ["Dilempar. Pecah jadi api.", "Thrown. Breaks into flames."],
  };
  const SRC = {
    farm: ["Panen Barley yang matang. Tanam di Farm Soil dekat rumah.", "Harvest ripe Barley. Plant it on Farm Soil near home."],
    fish: ["Ditangkap dengan pancing: pegang lalu klik di air.", "Caught with a rod: hold it and click on water."],
    fish_ice: ["Ditangkap lewat lubang di es.", "Caught through a hole in the ice."],
    fish_lava: ["Ditangkap di lava dengan Emberglass Rod.", "Caught in lava with an Emberglass Rod."],
    tree: ["Kadang jatuh dari pohon yang ditebang.", "Sometimes drops from a felled tree."],
    find: ["Ditemukan di peti, vault dan tempat tua di bawah tanah.", "Found in chests, vaults and old places underground."],
  };
  const pick = (pair) => pair[lang() === "en" ? 1 : 0];

  let D = null;
  const by = {};
  async function load() {
    const get = (f) => fetch(`data/${f}.json`).then((r) => r.json());
    const [items, tiles, mobs, recipes, world] = await Promise.all(["items", "tiles", "creatures", "recipes", "world"].map(get));
    D = { items, tiles, mobs, recipes, world };
    by.item = Object.fromEntries(items.map((x) => [x.id, x]));
    by.tile = Object.fromEntries(tiles.map((x) => [x.id, x]));
    by.mob = Object.fromEntries(mobs.map((x) => [x.id, x]));
    by.biome = Object.fromEntries(world.biomes.map((x) => [x.id, x]));
    by.station = Object.fromEntries(world.stations.map((x) => [x.id, x]));
  }

  // Sprites scale by whole steps (site.js fitIcons), so pixels stay square.
  const img = (src, cls = "px fit", size = 48) => `<img class="${cls}" data-box="${size}" src="img/icons/${src}.png" alt="" width="${size}" height="${size}" loading="lazy" decoding="async">`;
  const slot = (src, size) => `<span class="slot">${img(src, "px fit", size)}</span>`;
  const mini = (id, n) => {
    const i = by.item[id];
    return `<a class="mini" href="items.html#${id}">${img(`i_${id}`, "px fit", 24)}${n ? `${n} ` : ""}${esc(i ? i.name : id)}</a>`;
  };
  const miniMob = (id) => `<a class="mini" href="creatures.html#${id}">${img(`c_${id}`, "px fit", 24)}${esc(by.mob[id].name)}</a>`;
  const miniTile = (id) => by.tile[id] ? `<a class="mini" href="blocks.html#${id}">${img(`t_${id}`, "px fit", 24)}${esc(by.tile[id].name)}</a>` : esc(id);
  const stationName = (id) => id === "hand" ? T("Tangan", "By hand") : by.station[id].name;
  const stationIcon = (id) => by.station[id].item ? img(`i_${by.station[id].item}`, "px fit", 20) : "";
  const recipeRow = (r) => `<div class="recipe">${r.needs.map(([i, n]) => mini(i, n)).join("")}<span class="arrow" aria-label="${T("menjadi", "makes")}">→</span>${mini(r.out, r.n > 1 ? `${r.n}×` : "")}<span class="at">${stationIcon(r.at)}${esc(stationName(r.at))}</span></div>`;
  const stat = (k, v) => `<div class="stat"><b>${v}</b><span>${w(k)}</span></div>`;
  const toolWords = (t, tier) => `${w(t)}${tier > 0 ? ` tier ${tier}+` : ""}`;
  const homes = (ids) => ids.map((b) => by.biome[b] ? by.biome[b].name : b).join(", ");

  // ---- What each kind shows.
  const KINDS = {
    items: {
      list: () => D.items,
      groups: () => ["all", ...D.world.cats],
      group: (x) => x.cat,
      text: (x) => `${x.name} ${x.id}`,
      card: (x) => {
        const s = x.stats;
        const tags = [`<span class="tag">${w(x.cat)}</span>`];
        if (s.power) tags.push(`<span class="tag g">${w(s.tool)} · ${num(s.power)} · tier ${s.tier}</span>`);
        if (s.dmg) tags.push(`<span class="tag r">${num(s.dmg)} ${T("serangan", "dmg")}</span>`);
        if (s.armor) tags.push(`<span class="tag t">${num(s.armor)} ${T("zirah", "armour")}</span>`);
        if (s.heal) tags.push(`<span class="tag t">+${num(s.heal)} ${T("nyawa", "health")}</span>`);
        if (s.light && x.cat !== "light") tags.push(`<span class="tag g">${T("cahaya", "light")}</span>`);
        return { icon: `i_${x.id}`, name: x.name, tags, note: x.desc };
      },
      sheet: (x) => {
        const s = x.stats;
        let h = `<q lang="en">${esc(x.desc)}</q>`;
        const st = [];
        if (s.power) st.push(stat("power", num(s.power)), stat("tier", s.tier));
        if (s.dmg) st.push(stat("dmg", num(s.dmg)));
        if (s.rate) st.push(stat("rate", num(s.rate)));
        if (s.armor) st.push(stat("armor", num(s.armor)));
        if (s.heal !== undefined) st.push(stat("heal", num(s.heal)), stat("nourish", num(s.food)));
        if (s.lure) st.push(stat("lureP", num(s.lure)));
        if (x.stack > 1) st.push(stat("stack", x.stack));
        h += `<div class="stats">${st.join("")}</div>`;
        const fx = [];
        if (s.tool === "Ice") fx.push(T("Alat: mengebor lubang di es.", "Tool: drills holes in ice."));
        else if (s.tool) fx.push(T(`Alat: ${w(s.tool)}. Tier ${s.tier} bisa menggali bahan sampai tier ${s.tier}.`, `Tool: ${w(s.tool)}. Tier ${s.tier} breaks materials up to tier ${s.tier}.`));
        if (s.charm && CHARM[s.charm]) fx.push(`${T("Jimat, klik kanan untuk memakai", "Charm, right-click to wear")}: ${pick(CHARM[s.charm])}`);
        if (s.buff && BUFF[s.buff]) fx.push(`${pick(BUFF[s.buff])}, ${s.secs} ${T("detik", "s")}`);
        if (s.pot && POT[s.pot]) fx.push(pick(POT[s.pot]));
        if (s.wear === "Cold") fx.push(T("Menahan dingin. Simpan di tas, nanti dipakai sendiri.", "Keeps the cold off. Keep it in your pack and you put it on when it is time."));
        if (s.wear === "Heat") fx.push(T("Menahan panas. Simpan di tas, nanti dipakai sendiri.", "Keeps the heat off. Keep it in your pack and you put it on when it is time."));
        if (s.calls) fx.push(T(`Memanggil ${by.mob[s.calls].name}, ${s.climate == 9 ? "di bawah langit malam terbuka" : `di ${CLIMATE[s.climate][0]}`}. Bersiaplah.`, `Calls ${by.mob[s.calls].name}, ${s.climate == 9 ? "under the open night sky" : `in the ${CLIMATE[s.climate][1]}`}. Be ready.`));
        if (s.use === "crate") fx.push(T("Klik untuk membuka.", "Click to open."));
        if (s.use === "map") fx.push(T("Menandai tempat jauh di petamu.", "Marks a far place on your map."));
        if (s.ammo) fx.push(w("ammo"));
        if (s.burn) fx.push(w("burn"));
        if (s.light) fx.push(w("light_on"));
        if (fx.length) h += `<ul style="margin-top:12px">${fx.map((f) => `<li>${f}</li>`).join("")}</ul>`;
        h += `<h4>${w("get")}</h4><ul>${x.get.map((g) => `<li>${source(g, x)}</li>`).join("")}</ul>`;
        const made = D.recipes.filter((r) => r.out === x.id);
        if (made.length) h += `<h4>${w("made")}</h4>${made.map(recipeRow).join("")}`;
        if (x.uses.length) h += `<h4>${w("uses")}</h4><div>${x.uses.map((u) => mini(u)).join("")}</div>`;
        if (x.tile && by.tile[x.tile]) h += `<h4>${T("Blok", "Block")}</h4><div>${miniTile(x.tile)}</div>`;
        return { icon: `i_${x.id}`, name: x.name, sub: w(x.cat), body: h };
      },
    },
    blocks: {
      list: () => D.tiles,
      groups: () => ["all", "block", "ore", "plant", "object"],
      group: (x) => x.group,
      text: (x) => `${x.name} ${x.id}`,
      card: (x) => {
        const tags = [`<span class="tag">${w(x.group)}</span>`];
        if (x.hard >= 0) tags.push(`<span class="tag g">${toolWords(x.tool, x.tier)}</span>`);
        if (x.light) tags.push(`<span class="tag g">${T("cahaya", "light")}</span>`);
        const note = x.in.length ? `${w("found")} ${homes(x.in)}` : x.drop && by.item[x.drop] ? `${w("gives")} ${by.item[x.drop].name}` : "";
        return { icon: `t_${x.id}`, name: x.name, tags, note };
      },
      sheet: (x) => {
        const st = [];
        if (x.hard >= 0) st.push(stat("hard", num(x.hard)), stat("tier", x.tier));
        let h = `<div class="stats">${st.join("")}</div><ul style="margin-top:12px">`;
        h += x.hard < 0 ? `<li>${w("unbreak")}</li>` : `<li>${T("Paling cepat dengan", "Fastest with")} ${toolWords(x.tool, x.tier)}.</li>`;
        if (x.light) h += `<li>${w("light_on")}</li>`;
        if (x.loose) h += `<li>${w("loose")}</li>`;
        if (x.climb) h += `<li>${w("climb")}</li>`;
        h += "</ul>";
        if (x.drop && by.item[x.drop]) h += `<h4>${w("gives")}</h4><div>${mini(x.drop, x.n > 1 ? `${x.n}×` : "")}</div>`;
        if (x.in.length) h += `<h4>${w("found")}</h4><p>${esc(homes(x.in))}</p>`;
        return { icon: `t_${x.id}`, name: x.name, sub: w(x.group), body: h };
      },
    },
    creatures: {
      list: () => D.mobs,
      groups: () => ["all", "wild", "boss", "raid", "dark"],
      group: (x) => x.boss ? "boss" : x.comes === "raid" ? "raid" : x.comes === "tide" || x.comes === "stir" || x.biomes.includes("hush") ? "dark" : "wild",
      text: (x) => `${x.name} ${x.id}`,
      card: (x) => {
        const tags = [`<span class="tag r">${num(x.hp)} ${T("nyawa", "hp")}</span>`];
        if (x.dmg) tags.push(`<span class="tag">${num(x.dmg)} ${T("serangan", "dmg")}</span>`);
        if (x.boss) tags.push(`<span class="tag g">${w("boss")}</span>`);
        return { icon: `c_${x.id}`, name: x.name, tags, note: where(x) };
      },
      sheet: (x) => {
        const st = [stat("hp", num(x.hp)), stat("dmg", num(x.dmg))];
        if (x.armor) st.push(stat("armor", num(x.armor)));
        st.push(stat("speed", num(x.speed)), stat("hear", num(x.hear)));
        let h = `<div class="stats">${st.join("")}</div>`;
        h += `<h4>${w("lives")}</h4><p>${esc(where(x))}</p>`;
        h += `<h4>${w("temper")}</h4><p>${pick(TEMPER[x.temper])}${x.lava ? ` ${w("lava")}.` : ""}</p>`;
        if (x.drops.length) h += `<h4>${w("drops")}</h4><div>${x.drops.map(([i, n, p]) => `${mini(i, n > 1 ? `${n}×` : "")}${p < 1 ? `<small class="dim">${Math.round(p * 100)}%</small> ` : ""}`).join("")}</div>`;
        return { icon: `c_${x.id}`, name: x.name, sub: x.boss ? w("boss") : "", body: h };
      },
    },
    recipes: {
      list: () => D.recipes.map((r, i) => ({ ...r, id: `${r.out}-${i}` })),
      groups: () => ["all", ...D.world.stations.map((s) => s.id)],
      group: (x) => x.at,
      label: (g) => g === "all" ? w("all") : stationName(g),
      text: (x) => [x.out, ...x.needs.map((n) => n[0])].map((i) => by.item[i] ? by.item[i].name : i).join(" "),
      row: (x) => {
        const o = by.item[x.out];
        return `<div class="rcard"><a class="rhead" href="items.html#${x.out}">${slot(`i_${x.out}`, 48)}<span><b>${esc(o.name)}${x.n > 1 ? ` <span class="dim">×${x.n}</span>` : ""}</b><small>${stationIcon(x.at)}${esc(stationName(x.at))}</small></span></a><div>${x.needs.map(([i, n]) => mini(i, n)).join("")}</div></div>`;
      },
    },
  };
  const K = KINDS[kind];

  function where(x) {
    if (x.comes === "wild") {
      let s = homes(x.biomes);
      if (x.biomes.includes("surface") && x.climates.length) s += ` (${x.climates.map((c) => pick(CLIMATE[c])).join(", ")})`;
      if (x.when !== "any") s += `, ${w(x.when)}`;
      return s;
    }
    if (x.comes === "lure") return T(`Dipanggil dengan ${by.item[x.lure].name}`, `Called with a ${by.item[x.lure].name}`);
    return pick(COMES[x.comes]);
  }
  function source(g, it) {
    switch (g.k) {
      case "dig": {
        const t = by.tile[g.tile];
        const how = g.tool === "hand" ? T("ambil dengan tangan", "by hand") : `${T("pakai", "with")} ${toolWords(g.tool, g.tier)}${g.hand ? ` (${w("or_hand")})` : ""}`;
        return `${t ? miniTile(g.tile) : esc(g.tile)} ${how}${g.in.length ? `. ${w("found")} ${esc(g.in.join(", "))}` : ""}`;
      }
      case "drop": return `${w("dropsby")} ${g.from.map(miniMob).join("")}`;
      case "craft": return T("Dibuat, lihat resep di bawah.", "Crafted, see the recipe below.");
      case "trade": return `${w("tradeby")} ${g.from.join(", ")}`;
      default: return pick(SRC[g.k === "fish" && ["smelt", "burbot", "rime_pike"].includes(x.id) ? "fish_ice" : g.k] || SRC.find);
    }
  }

  // ---- Filtering.
  let group = "all";
  let q = "";
  function chips() {
    const el = $("#chips");
    el.innerHTML = K.groups().map((g) => `<button class="chip" type="button" data-g="${g}" aria-pressed="${g === group}">${esc(K.label ? K.label(g) : w(g))}</button>`).join("");
  }
  function draw() {
    const f = fold(q.trim());
    const list = K.list().filter((x) => (group === "all" || K.group(x) === group) && (!f || fold(K.text(x)).includes(f)));
    $("#count").textContent = `${list.length} ${w("shown")}`;
    if (!list.length) { $("#cards").innerHTML = `<p class="empty">${w("none")}</p>`; return; }
    $("#cards").innerHTML = list.map((x) => {
      if (K.row) return K.row(x);
      const c = K.card(x);
      return `<button class="entry" type="button" data-id="${x.id}">${slot(c.icon, 64)}<div><h3>${esc(c.name)}</h3><div class="tags">${c.tags.join("")}</div>${c.note ? `<p class="note">${esc(c.note)}</p>` : ""}</div></button>`;
    }).join("");
    window.fitIcons($("#cards"));
  }

  // ---- The detail sheet follows the address, so every entry has a link.
  const sheet = $("#sheet");
  function openSheet(id) {
    if (!K.sheet) return;
    const x = K.list().find((e) => e.id === id);
    if (!x) return;
    const s = K.sheet(x);
    $("#sheet-body").innerHTML = `<header>${slot(s.icon, 80).replace("slot", "slot big")}<div><h2 id="sheet-title">${esc(s.name)}</h2>${s.sub ? `<span class="pill">${esc(s.sub)}</span>` : ""}</div><button class="x ibtn" type="button" aria-label="${w("close")}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg></button></header>${s.body}`;
    window.fitIcons($("#sheet-body"));
    if (!sheet.open) sheet.showModal();
    $("#sheet-body .x").focus();
  }
  function fromHash() {
    const id = decodeURIComponent(location.hash.slice(1));
    if (id) openSheet(id);
    else if (sheet.open) sheet.close();
  }

  document.addEventListener("DOMContentLoaded", async () => {
    await load();
    chips();
    draw();
    fromHash();
    $("#q").addEventListener("input", (e) => { q = e.target.value; draw(); });
    $("#chips").addEventListener("click", (e) => {
      const b = e.target.closest("[data-g]");
      if (!b) return;
      group = b.dataset.g;
      chips();
      draw();
    });
    $("#cards").addEventListener("click", (e) => {
      const b = e.target.closest(".entry");
      if (b) location.hash = b.dataset.id;
    });
    sheet.addEventListener("click", (e) => {
      if (e.target === sheet || e.target.closest(".x")) sheet.close();
    });
    sheet.addEventListener("close", () => {
      if (location.hash) history.replaceState(null, "", location.pathname + location.search);
    });
    window.addEventListener("hashchange", fromHash);
    document.addEventListener("lang", () => { chips(); draw(); if (sheet.open) fromHash(); });
  });
})();
