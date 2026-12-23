// The parts of the guide pages that come from data: keys, roles, clans, layers, omens, places.
(() => {
  const $ = (s) => document.querySelector(s);
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const en = () => lang() === "en";
  const get = (f) => fetch(`data/${f}`).then((r) => (f.endsWith(".json") ? r.json() : r.text()));

  // ---- Indonesian for text the game only has in English. Unknown lines fall back to the game's words.
  const ID = {
    // Controls, by the game's own key labels.
    "A D, W S": "Bergerak. Panjat dinding dengan menahan arah ke dinding",
    "Space": "Lompat. Dari dinding, lompat menjauh",
    "Left mouse": "Gali, tebang, pukul, pasang yang kamu pegang",
    "Right mouse": "Pakai benda. Pasang atau gali dinding belakang",
    "1 to 0, wheel": "Pilih yang kamu pegang",
    "Q": "Call: menyalakan bijih dan tempat tersembunyi",
    "E": "Pakai: api unggun, stasiun, pintu, Kin, kuil segel",
    "X": "Bilang nanti saja saat Kin meminta sesuatu",
    "H (hold)": "Pulang, atau berangkat dari rumah",
    "B": "Rencanakan galian dan bangunan untuk para Kin",
    "C": "Tas, crafting dan Stores",
    "Tab, Alt+click": "Kendalikan Kin lain: yang berikutnya, atau yang kamu klik",
    "K": "Kin: tugas, peran, perlengkapan, anggota baru, rally",
    "T  M": "Koloni dan peta",
    "L": "Almanac: semua tentang dunia ini",
    "Double-tap A/D": "Melesat, dengan jimat yang tepat",
    "Shift": "Melesat. Shift-klik: buat sepuluh, ambil satu",
    "Esc": "Tutup, jeda",
    "F3": "Tampilkan frame rate",
    // Roles and jobs.
    Helper: "Mengerjakan sedikit dari semuanya.",
    Digger: "Menggali yang kamu tandai, lalu menebang kayu.",
    Builder: "Membangun yang kamu rencanakan, lalu menebang kayu.",
    Grower: "Bertani dan memasak untuk semua.",
    Guard: "Bekerja dekat rumah, dan berdiri di depan saat bahaya datang.",
    Dig: "Menggali tanah dan bijih yang kamu tandai dengan B.",
    Build: "Memasang blok yang kamu rencanakan dengan B, dari Stores.",
    Farm: "Memanen dan menanam barley, beri dan jamur dekat rumah.",
    Cook: "Memenuhi pesanan stasiunmu dari Stores, dan memasak di Kitchen.",
    Wood: "Menebang pohon dekat rumah dan membawa pulang yang berserakan.",
    // Omens.
    ringing: "Suara terdengar lebih jauh, dan kedalaman lebih cepat gelisah.",
    looseearth: "Langit-langit mudah runtuh, tapi urat bijih kaya.",
    longnights: "Malam lebih panjang.",
    plenty: "Lebih banyak hewan, beri dan pengembara.",
    thinveil: "Hush lebih sering naik, dan meninggalkan lebih banyak barang.",
    starfall: "Kuarsa terang ada di mana-mana. Kedalaman lebih cepat gelisah.",
    // Places.
    hearth: "Tempat koloni dimulai. Stores bisa dibuka di sini, dan Kin yang belum punya rumah tidur di sekitarnya.",
    seal: "Kuil tua di atas segel stillstone. Pasang kunci lapisan ini, lalu tahan dari Hush. Segel pecah dan lapisan di bawahnya terbuka.",
    lastseal: "Kuil di dasar the Hush. Pecahkan segel ini dan the Below terbuka.",
    hold: "Desa klan lain. Barter dengan mereka, dan mereka mungkin membantu.",
    warren: "Sarang para Dimmer. Kosongkan, dan perampok yang datang berkurang.",
    hut: "Rumah kosong di permukaan. Tempat berteduh gratis, kadang ada persediaan.",
    camp: "Seseorang pernah berkemah di sini. Cari peti.",
    vault: "Ruang tertutup berisi barang bagus, sering dijaga.",
    shrine: "Tempat yang tenang. Istirahat di sini.",
    lake: "Air dalam: ikan, dan tahan napas.",
    gallery: "Gua besar terbuka dengan gema dan bijih.",
    garden: "Tumbuhan bawah tanah: jamur, glowcap, beri.",
    bones: "Sesuatu yang besar mati di sini. Tulang dan barang tua.",
    ruin: "Rumah tua tiga lantai yang runtuh, dengan tangga di antaranya. Ada peti di atas dan di bawah.",
    works: "Tambang yang sudah ditinggalkan. Keretanya penuh, dan liftnya bisa diperbaiki dengan tali, papan dan tembaga.",
    bridge: "Jembatan batu di atas lubang besar. Rumah jaga di tengahnya aman untuk istirahat.",
    callvault: "Terkunci jeruji. Tiga batu di sekitarnya mendengarkan. Pakai Call di dekat tiap batu dan jerujinya terbuka.",
    lightvault: "Terkunci jeruji. Tiga batu di sekitarnya gelap. Pasang obor di samping tiap batu dan jerujinya terbuka.",
    sleeper: "Sesuatu yang besar tidur di atas hartanya. Ia bangun oleh suara. Melangkah dan menggali pelan, atau bersiaplah.",
    tower: "Panjat dan pakai teropongnya. Tanah di sekitarnya masuk ke petamu.",
    loft: "Tinggi di atas bukit. Bangun jalan ke sana. Skybloom dan cloudstone tidak ada di tempat lain.",
    // Twists of the Below.
    twist_dim: "Cahaya hanya menjangkau setengah jarak di sini.",
    twist_brittle: "Langit-langitnya rapuh. Hati-hati menggali dan berteriak.",
    twist_flooded: "Air mengisi tempat yang rendah.",
    twist_vents: "Uap panas menyembur dari lantai. Membakar, dan melemparmu tinggi.",
    twist_rich: "Urat bijihnya tebal, dan makhluk menjaganya.",
    twist_echoing: "Semua suara terdengar dua kali lebih jauh. Begitu juga Call.",
    twist_webbed: "Jaring tebal memperlambatmu. Bilah atau alat bisa membersihkannya.",
    twist_still: "Udaranya diam. Obor padam setelah beberapa lama. Lentera bertahan.",
    twist_heavy: "Tubuhmu lebih berat di sini. Lompatan pendek dan jatuh lebih cepat melukai.",
    twist_weightless: "Tubuhmu lebih ringan di sini. Lompat tinggi dan jatuh pelan.",
    twist_wild: "Tumbuhan liar di mana-mana, dan sebagian besar bisa dimakan.",
    twist_hollow: "Lubang-lubang besar terbuka di bawah kakimu.",
  };
  // The game's English sometimes joins clauses with a semicolon: the site uses two sentences.
  const plain = (s) => s.replace(/;\s*(\w)/g, (_, c) => `. ${c.toUpperCase()}`);
  const say = (key, english) => plain(en() ? english : ID[key] || english);

  // ---- Controls: a keyboard drawn from the game's controls list.
  const ROWS = [
    ["Esc", "gap", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    ["Tab:w15", "Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
    ["Caps:w175", "A", "S", "D", "F", "G", "H", "J", "K", "L"],
    ["Shift:w2", "Z", "X", "C", "V", "B", "N", "M"],
    ["Alt:w15", "Space:w6"],
  ];
  function keysOf(label) {
    const s = label.replace(/\(.*?\)/g, "");
    if (/^Double-tap/.test(s)) return [];
    const out = [];
    if (/1 to 0/.test(s)) out.push(..."1234567890");
    if (/Left mouse/.test(s)) out.push("LMB");
    if (/Right mouse/.test(s)) out.push("RMB");
    if (/wheel/.test(s)) out.push("WHEEL");
    for (const t of s.replace(/1 to 0|Left mouse|Right mouse|wheel/g, "").split(/[\s,/]+/)) if (t) out.push(t);
    return out;
  }
  async function controls() {
    const world = await get("world.json");
    const rows = world.controls.map((c, i) => ({ ...c, i, keys: keysOf(c.keys) }));
    const owner = {};
    for (const r of rows) for (const k of r.keys) owner[k] ??= r.i;
    // One word per key: a short name where we have one, else its part of a list like "T  M  J",
    // else the first word of what it does.
    const WORD = {
      "A D, W S": ["Gerak", "Move"], "Space": ["Lompat", "Jump"], "Left mouse": ["Gali", "Dig"], "Right mouse": ["Pakai", "Use"],
      "1 to 0, wheel": ["Pilih", "Hold"], "Q": ["Call", "Call"], "E": ["Pakai", "Use"], "X": ["Nanti", "Not now"], "H (hold)": ["Pulang", "Home"],
      "B": ["Rencana", "Plan"], "C / Tab": ["Tas", "Pack"], "K": ["Kin", "Kin"], "L": ["Almanac", "Almanac"],
      "Shift": ["Melesat", "Dash"], "Esc": ["Tutup", "Close"],
    };
    const short = (r, key) => {
      const label = world.controls[r.i].keys;
      if (WORD[label]) return WORD[label][en() ? 1 : 0];
      const text = say(label, r.does);
      const parts = text.split(/,\s*/);
      if (/\S\s{2,}\S/.test(label) && parts.length === r.keys.length) return parts[r.keys.indexOf(key)];
      return text.split(/[\s.:,]/)[0];
    };
    const draw = () => {
      $("#kb").innerHTML = ROWS.map((row) => `<div class="row">${row.map((k) => {
        if (k === "gap") return `<span class="gap"></span>`;
        const [name, wd] = k.split(":");
        const r = owner[name] !== undefined ? rows[owner[name]] : null;
        const label = r ? short(r, name) : "";
        return `<span class="key ${wd || ""} ${r ? "on" : ""}" ${r ? `data-row="${r.i}"` : ""}>${name}${r ? `<small>${esc(label)}</small>` : ""}</span>`;
      }).join("")}</div>`).join("");
      $("#keytable tbody").innerHTML = world.controls.map((c, i) => `<tr data-row="${i}"><td>${c.keys.split(/\s*,\s*|\s{2,}/).map((k) => `<kbd class="k">${esc(k)}</kbd>`).join(" ")}</td><td>${esc(say(c.keys, c.does))}</td></tr>`).join("");
      const m = document.querySelector(".mouse");
      m.querySelector(".l").dataset.row = owner.LMB;
      m.querySelector(".r").dataset.row = owner.RMB;
      m.querySelector(".w").dataset.row = owner.WHEEL;
    };
    draw();
    const mark = (i) => document.querySelectorAll("[data-row]").forEach((el) => el.classList.toggle("sel", el.dataset.row === String(i)));
    $("#keymap").addEventListener("mouseover", (e) => { const k = e.target.closest("[data-row]"); mark(k ? k.dataset.row : -1); });
    $("#keytable").addEventListener("mouseover", (e) => { const k = e.target.closest("[data-row]"); mark(k ? k.dataset.row : -1); });
    document.addEventListener("lang", draw);
  }

  // ---- Colony: roles, jobs, skills and clans.
  async function colony() {
    const world = await get("world.json");
    const draw = () => {
      const jobs = world.jobs.map((j) => j.name);
      const lvl = [T("mati", "off"), T("rendah", "low"), T("normal", "normal"), T("tinggi", "high")];
      $("#roles-table").innerHTML = `<thead><tr><th>${T("Peran", "Role")}</th><th>${T("Apa yang dikerjakan", "What they do")}</th>${jobs.map((j) => `<th>${esc(j)}</th>`).join("")}</tr></thead><tbody>${world.roles.map((r) => `<tr><td><b>${esc(r.name)}</b></td><td>${esc(say(r.name, r.text))}</td>${r.jobs.map((j) => `<td><span class="cells" title="${lvl[j]}" aria-label="${lvl[j]}">${[1, 2, 3].map((n) => `<i class="${j >= n ? `l${j}` : ""}"></i>`).join("")}</span></td>`).join("")}</tr>`).join("")}</tbody>`;
      $("#jobs").innerHTML = world.jobs.map((j) => `<div class="card"><h3>${esc(j.name)}</h3><p>${esc(say(j.name, j.text))}</p></div>`).join("");
      $("#skills").textContent = world.skills.join(", ");
      $("#clans-list").innerHTML = world.clans.map((c) => `<div class="card lift" style="border-top:3px solid rgb(${c.color})"><h3>${esc(c.name)}</h3><p class="dim" lang="en">${esc(c.craft)}</p><p style="margin:0">${c.wares.slice(0, 6).map((i) => `<a class="mini" href="items.html#${i}"><img class="px" src="img/icons/i_${i}.png" alt="" width="22" height="22" loading="lazy">${esc(i.replace(/_/g, " "))}</a>`).join("")}</p></div>`).join("");
    };
    draw();
    document.addEventListener("lang", draw);
    // Ware names come from items.json, so the chips read like the game.
    const items = Object.fromEntries((await get("items.json")).map((i) => [i.id, i.name]));
    for (const a of document.querySelectorAll("#clans-list .mini")) {
      const id = a.getAttribute("href").split("#")[1];
      a.lastChild.textContent = items[id] || id;
    }
  }

  // ---- World: layers, omens, places.
  async function world() {
    const w = await get("world.json");
    const tiles = Object.fromEntries((await get("tiles.json")).map((t) => [t.id, t.name]));
    const B = Object.fromEntries(w.biomes.map((b) => [b.id, b]));
    const stack = [["surface"], ["rootways", "stonewood"], ["chime", "glowmoss", "weft"], ["drowned", "frost", "salt"], ["ember", "ossuary", "rust"], ["hush"]];
    const draw = () => {
      $("#layers-list").innerHTML = stack.map((ids, i) => {
        const b = ids.map((id) => B[id]);
        const [r, g, bl] = b[0].hue.map((v) => Math.round(Math.min(1, v * 0.9) * 255));
        const bg = `linear-gradient(90deg, rgb(${r * 0.55 | 0},${g * 0.55 | 0},${bl * 0.55 | 0}), rgb(${r * 0.3 | 0},${g * 0.3 | 0},${bl * 0.3 | 0}))`;
        const ores = [...new Set(b.flatMap((x) => x.ores))].map((o) => tiles[o] || o).join(", ");
        const depth = i === 0 ? T("permukaan", "surface") : T(`lapisan ${i}`, `layer ${i}`);
        const liquid = b.some((x) => x.liquid === "lava") ? T(" Ada lava.", " Lava pools.") : "";
        return `<div class="layer" style="background:${bg}"><div><span class="d">${depth}</span><br><b>${b.map((x) => esc(x.name)).join(T(" atau ", " or "))}</b></div><span>${T("Batu", "Stone")}: ${esc(b.map((x) => tiles[x.stone] || x.stone).join(", "))}. ${T("Bijih", "Ore")}: ${esc(ores)}.${liquid}</span></div>`;
      }).join("");
      $("#omens-list").innerHTML = w.omens.map((o) => `<div class="card"><h3>${esc(o.name)}</h3><p>${esc(say(o.id, o.text))}</p></div>`).join("");
      $("#twists-list").innerHTML = w.twists.map((t) => `<div class="card"><h3>${esc(t.name)}</h3><p>${esc(say(`twist_${t.id}`, t.text))}</p></div>`).join("");
      $("#places-list").innerHTML = w.places.map((p) => `<div class="card"><h3>${esc(p.name)}</h3><p>${esc(say(p.id, p.text))}</p></div>`).join("");
    };
    draw();
    document.addEventListener("lang", draw);
  }


  document.addEventListener("DOMContentLoaded", () => {
    const page = document.body.dataset.page;
    ({ controls, colony, world })[page]?.();
  });
})();
