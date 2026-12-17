// Theme, language, and the search palette shared by every page. No dependencies.
(() => {
  const root = document.documentElement;
  const store = (k, v) => { try { v === undefined ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch (e) {} };

  // ---- Language: pages are written in Indonesian, English comes from js/en.js.
  const lang = () => root.lang === "en" ? "en" : "id";
  function applyLang(to) {
    const en = to === "en";
    root.lang = to;
    for (const el of document.querySelectorAll("[data-i18n]")) {
      if (el.dataset.id === undefined) el.dataset.id = el.innerHTML;
      const v = en ? window.EN[el.dataset.i18n] : el.dataset.id;
      if (v !== undefined) el.innerHTML = v;
    }
    for (const el of document.querySelectorAll("[data-i18n-a]")) {
      const [attr, key] = el.dataset.i18nA.split(":");
      if (el.dataset.idA === undefined) el.dataset.idA = el.getAttribute(attr);
      el.setAttribute(attr, en ? window.EN[key] : el.dataset.idA);
    }
    const t = document.querySelector("[data-i18n-title]");
    if (t) {
      if (t.dataset.id === undefined) t.dataset.id = t.textContent;
      document.title = en ? window.EN[t.dataset.i18nTitle] : t.dataset.id;
    }
    root.classList.remove("swap");
    document.dispatchEvent(new CustomEvent("lang", { detail: to }));
  }
  window.lang = lang;

  // ---- Words used by the scripts that draw pages from data.
  window.T = (id, en) => lang() === "en" ? en : id;

  // ---- Theme: follows the system until the visitor picks one.
  function toggleTheme() {
    const dark = root.dataset.theme ? root.dataset.theme === "dark" : !matchMedia("(prefers-color-scheme: light)").matches;
    root.dataset.theme = dark ? "light" : "dark";
    store("theme", root.dataset.theme);
  }

  // ---- Search over every page, item, tile and creature.
  let index = null;
  const PAGES = [
    ["start", "Mulai: 10 menit pertama", "Start: the first 10 minutes", "i_workbench"],
    ["controls", "Kontrol", "Controls", "i_torch"],
    ["colony#lantern", "Lantern: kendalikan Kin lain", "Lantern: steer another Kin", "i_lantern"],
    ["colony#roles", "Peran dan tugas Kin", "Kin roles and jobs", "i_garb_miner"],
    ["colony#people", "Anggota baru", "Newcomers", "i_bed"],
    ["colony#danger", "Serangan Dimmer dan Hush Tide", "Dimmer raids and Hush Tides", "c_dimmer"],
    ["colony#clans", "Klan lain dan barter", "Other clans and barter", "i_copperplate"],
    ["colony#songs", "Lagu dan lonceng", "Songs and bells", "t_bell"],
    ["world#layers", "Lapisan bawah tanah", "Underground layers", "t_chimestone"],
    ["world#time", "Hari, cuaca, malam khusus", "Days, weather, special nights", "i_glowpot"],
    ["world#omens", "Pertanda", "Omens", "i_old_map"],
    ["world#places", "Tempat", "Places", "t_chest"],
    ["world#stir", "Stir dan The Listener", "Stir and The Listener", "c_listener"],
  ];
  async function load() {
    if (index) return index;
    const get = (f) => fetch(`data/${f}.json`).then((r) => r.json());
    const [items, tiles, mobs] = await Promise.all([get("items"), get("tiles"), get("creatures")]);
    index = [];
    for (const [href, id, en, ic] of PAGES) index.push({ href: `${href.replace("#", ".html#")}${href.includes("#") ? "" : ".html"}`, name: { id, en }, kind: "page", icon: ic });
    for (const i of items) index.push({ href: `items.html#${i.id}`, name: i.name, kind: "item", icon: `i_${i.id}`, extra: i.cat });
    for (const t of tiles) index.push({ href: `blocks.html#${t.id}`, name: t.name, kind: "tile", icon: `t_${t.id}` });
    for (const c of mobs) index.push({ href: `creatures.html#${c.id}`, name: c.name, kind: "mob", icon: `c_${c.id}` });
    return index;
  }
  const KIND = { page: ["Halaman", "Page"], item: ["Item", "Item"], tile: ["Blok", "Block"], mob: ["Makhluk", "Creature"] };
  const fold = (s) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
  function score(q, name) {
    const n = fold(name);
    if (n === q) return 100;
    if (n.startsWith(q)) return 80;
    if (n.split(/\s+/).some((w) => w.startsWith(q))) return 60;
    if (n.includes(q)) return 40;
    // Letters in order, for typos like "cpr pck".
    let i = 0;
    for (const ch of n) if (ch === q[i]) i++;
    return i === q.length ? 10 : 0;
  }
  let sel = 0;
  async function search(q) {
    const list = document.getElementById("palette-list");
    const all = await load();
    q = fold(q.trim());
    const nameOf = (e) => typeof e.name === "string" ? e.name : e.name[lang()];
    let hits = q
      ? all.map((e) => [score(q, nameOf(e)) + (e.kind === "page" ? 5 : 0), e]).filter((x) => x[0] > 0).sort((a, b) => b[0] - a[0]).map((x) => x[1])
      : all.filter((e) => e.kind === "page");
    hits = hits.slice(0, 30);
    sel = 0;
    list.innerHTML = hits.length
      ? hits.map((e, i) => `<li role="option"><a href="${e.href}" aria-selected="${i === 0}"><img class="px" src="img/icons/${e.icon}.png" alt="" width="32" height="32"><span>${nameOf(e)}</span><small>${KIND[e.kind][lang() === "en" ? 1 : 0]}</small></a></li>`).join("")
      : `<li class="empty">${T("Tidak ada hasil", "Nothing found")}</li>`;
  }
  function move(d) {
    const links = [...document.querySelectorAll("#palette-list a")];
    if (!links.length) return;
    sel = (sel + d + links.length) % links.length;
    links.forEach((a, i) => a.setAttribute("aria-selected", i === sel));
    links[sel].scrollIntoView({ block: "nearest" });
  }
  function openPalette() {
    const p = document.getElementById("palette");
    if (p.open) return;
    p.showModal();
    const input = p.querySelector("input");
    input.value = "";
    search("");
    input.focus();
  }

  document.addEventListener("DOMContentLoaded", () => {
    if (root.lang === "en") applyLang("en");
    const mac = /Mac|iPhone|iPad/.test(navigator.platform);
    for (const k of document.querySelectorAll(".search-btn kbd")) k.textContent = mac ? "⌘K" : "Ctrl K";
    document.querySelector("[data-lang]").addEventListener("click", () => {
      const to = lang() === "en" ? "id" : "en";
      store("lang", to === "en" ? "en" : undefined);
      applyLang(to);
    });
    document.querySelector("[data-theme-toggle]").addEventListener("click", toggleTheme);
    document.querySelector("[data-search]").addEventListener("click", openPalette);
    const p = document.getElementById("palette");
    const input = p.querySelector("input");
    input.addEventListener("input", () => search(input.value));
    input.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
      if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
      if (e.key === "Enter") {
        const a = document.querySelectorAll("#palette-list a")[sel];
        if (a) { e.preventDefault(); p.close(); location.href = a.href; }
      }
    });
    p.addEventListener("click", (e) => {
      if (e.target === p) p.close();
      if (e.target.closest("a")) p.close();
    });
    document.addEventListener("keydown", (e) => {
      const typing = /INPUT|TEXTAREA/.test(document.activeElement.tagName);
      if ((e.key === "k" || e.key === "K") && (e.metaKey || e.ctrlKey)) { e.preventDefault(); openPalette(); }
      else if (e.key === "/" && !typing) { e.preventDefault(); openPalette(); }
    });
    // Counts on the home page, straight from the data.
    const counts = document.querySelectorAll("[data-count]");
    if (counts.length) {
      const fill = async () => {
        for (const el of counts) {
          const n = (await fetch(`data/${el.dataset.count}.json`).then((r) => r.json())).length;
          el.textContent = el.dataset.count === "recipes" ? T(`${n} resep`, `${n} recipes`) : T(`${n} jenis`, `${n} kinds`);
        }
      };
      fill();
      document.addEventListener("lang", fill);
    }
  });
})();
