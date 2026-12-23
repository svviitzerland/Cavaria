// Language, menu, search and small touches shared by every page. No dependencies.
(() => {
  const root = document.documentElement;
  const store = (k, v) => { try { v === undefined ? localStorage.removeItem(k) : localStorage.setItem(k, v); } catch (e) {} };
  const $$ = (s, el = document) => [...el.querySelectorAll(s)];

  // ---- Language: pages are written in English. Indonesian comes from js/id.js, loaded only when asked for.
  const lang = () => root.lang === "id" ? "id" : "en";
  window.lang = lang;
  window.T = (id, en) => lang() === "id" ? id : en;
  let idText = null;
  function loadId() {
    if (window.ID_TEXT) return Promise.resolve(window.ID_TEXT);
    return idText ??= new Promise((ok, fail) => {
      const s = document.createElement("script");
      // pages.py stamps the page with id.js's hash, so a new deploy never reads an old cached copy.
      s.src = root.dataset.idv ? `js/id.js?v=${root.dataset.idv}` : "js/id.js";
      s.onload = () => ok(window.ID_TEXT);
      s.onerror = fail;
      document.head.append(s);
    });
  }
  async function applyLang(to) {
    let dict = null;
    if (to === "id") {
      try { dict = await loadId(); } catch (e) { to = "en"; }
    }
    root.lang = to;
    for (const el of $$("[data-i18n]")) {
      if (el.dataset.en === undefined) el.dataset.en = el.innerHTML;
      const v = dict ? dict[el.dataset.i18n] : el.dataset.en;
      if (v !== undefined) el.innerHTML = v;
    }
    for (const el of $$("[data-i18n-a]")) {
      for (const pair of el.dataset.i18nA.split(",")) {
        const [attr, key] = pair.split(":");
        const keep = `en_${attr.replace(/-/g, "_")}`;
        if (el.dataset[keep] === undefined) el.dataset[keep] = el.getAttribute(attr);
        const v = dict ? dict[key] : el.dataset[keep];
        if (v !== undefined) el.setAttribute(attr, v);
      }
    }
    const t = document.querySelector("[data-i18n-title]");
    if (t) {
      if (t.dataset.en === undefined) t.dataset.en = t.textContent;
      document.title = dict ? dict[t.dataset.i18nTitle] || t.dataset.en : t.dataset.en;
    }
    root.classList.remove("swap");
    document.dispatchEvent(new CustomEvent("lang", { detail: to }));
  }

  // ---- Sprites are drawn at whole-number scales, so every pixel stays square.
  function fit(img) {
    const box = +img.dataset.box || 32;
    const big = Math.max(img.naturalWidth, img.naturalHeight);
    if (!big) return;
    const s = big > box ? box / big : Math.floor(box / big);
    img.style.width = `${img.naturalWidth * s}px`;
    img.style.height = `${img.naturalHeight * s}px`;
  }
  window.fitIcons = (el = document) => {
    for (const img of $$("img.fit", el)) {
      if (img.complete) fit(img);
      else img.addEventListener("load", () => fit(img), { once: true });
    }
  };

  // ---- Search over every page, item, tile and creature.
  let index = null;
  const PAGES = [
    ["start", "Mulai: 10 menit pertama", "Start: the first 10 minutes", "i_workbench"],
    ["controls", "Kontrol", "Controls", "i_torch"],
    ["chat", "Chat dan perintah", "Chat and commands", "i_horn_bone"],
    ["chat#keeper", "Perintah untuk keeper", "Commands for keepers", "i_key_deep"],
    ["year#cold", "Dingin, panas dan pakaian hangat", "Cold, heat and warm clothes", "i_warm_coat"],
    ["year#winter", "Bersiap menghadapi musim dingin", "Getting ready for winter", "i_snow"],
    ["year#icefishing", "Memancing lewat lubang es", "Fishing through the ice", "i_ice_auger"],
    ["colony#stocks", "Persediaan koloni", "Colony stocks", "i_wood"],
    ["kin#ill", "Penyakit dan tempat tidur", "Illness and beds", "i_tea"],
    ["colony#lantern", "Lantern: kendalikan Kin lain", "Lantern: steer another Kin", "i_lantern"],
    ["colony#roles", "Peran dan tugas Kin", "Kin roles and jobs", "i_garb_miner"],
    ["colony#people", "Anggota baru", "Newcomers", "i_bed"],
    ["colony#danger", "Serangan Dimmer dan Hush Tide", "Dimmer raids and Hush Tides", "c_dimmer"],
    ["colony#clans", "Klan lain dan barter", "Other clans and barter", "i_copperplate"],
    ["colony#homes", "Rumah, ruangan dan renown", "Homes, rooms and renown", "t_bed"],
    ["kin", "Kin: suasana hati, teman, pertengkaran", "The Kin: moods, friends, quarrels", "i_tea"],
    ["kin#asks", "Permintaan Kin", "What the Kin ask for", "i_pie"],
    ["kin#goodbye", "Perpisahan dengan seorang Kin", "Saying goodbye to a Kin", "t_grave"],
    ["world#lands", "Delapan negeri di permukaan", "The eight lands", "t_trunk"],
    ["world#views", "Pemandangan di kejauhan", "The far views", "i_cloudstone"],
    ["world#layers", "Lapisan bawah tanah", "Underground layers", "t_chimestone"],
    ["world#time", "Hari, cuaca, malam khusus", "Days, weather, special nights", "i_glowpot"],
    ["world#omens", "Pertanda", "Omens", "i_old_map"],
    ["world#places", "Tempat", "Places", "t_chest"],
    ["world#stir", "Stir dan The Listener", "Stir and The Listener", "c_listener"],
    ["year", "Empat musim", "The four seasons", "t_flower"],
    ["year#stores", "Panen, ruang bawah tanah, makanan segar", "Harvest, cellars, fresh food", "i_barley"],
    ["year#water", "Danau, sungai dan laut", "Lakes, rivers and seas", "t_reed"],
    ["year#ice", "Es, lubang dan Ice Auger", "Ice, holes and the Ice Auger", "i_ice_auger"],
    ["year#fishing", "Memancing dan ikan besar", "Fishing and big fish", "i_rod_silver"],
    ["index#music", "Musik", "Music", "i_chime"],
    ["items", "Semua item", "All items", "i_pick_copper"],
    ["blocks", "Semua blok", "All blocks", "t_copper"],
    ["creatures", "Semua makhluk", "All creatures", "c_woolback"],
    ["recipes", "Semua resep", "All recipes", "i_planks"],
  ];
  async function load() {
    if (index) return index;
    const get = (f) => fetch(`data/${f}.json`).then((r) => r.json());
    const [items, tiles, mobs, commands] = await Promise.all([get("items"), get("tiles"), get("creatures"), get("commands")]);
    index = [];
    for (const [href, id, en, ic] of PAGES) index.push({ href: `${href.replace("#", ".html#")}${href.includes("#") ? "" : ".html"}`, name: { id, en }, kind: "page", icon: ic });
    for (const i of items) index.push({ href: `items.html#${i.id}`, name: i.name, kind: "item", icon: `i_${i.id}` });
    for (const t of tiles) index.push({ href: `blocks.html#${t.id}`, name: t.name, kind: "tile", icon: `t_${t.id}` });
    for (const c of mobs) index.push({ href: `creatures.html#${c.id}`, name: c.name, kind: "mob", icon: `c_${c.id}` });
    for (const c of commands) index.push({ href: `chat.html#cmd-${c.word}`, name: `/${c.word}`, kind: "cmd", icon: "i_horn_bone" });
    return index;
  }
  const KIND = { page: ["Halaman", "Page"], item: ["Item", "Item"], tile: ["Blok", "Block"], mob: ["Makhluk", "Creature"], cmd: ["Perintah", "Command"] };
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
      ? hits.map((e, i) => `<li role="option"><a href="${e.href}" aria-selected="${i === 0}"><span class="slot"><img class="px fit" data-box="32" src="img/icons/${e.icon}.png" alt="" width="32" height="32"></span><span>${nameOf(e)}</span><small>${KIND[e.kind][lang() === "id" ? 0 : 1]}</small></a></li>`).join("")
      : `<li class="empty">${T("Tidak ada hasil", "Nothing found")}</li>`;
    window.fitIcons(list);
  }
  function move(d) {
    const links = $$("#palette-list a");
    if (!links.length) return;
    sel = (sel + d + links.length) % links.length;
    links.forEach((a, i) => a.setAttribute("aria-selected", i === sel));
    links[sel].scrollIntoView({ block: "nearest" });
  }
  function openPalette() {
    const p = document.getElementById("palette");
    const menu = document.getElementById("menu");
    if (menu.open) menu.close();
    if (p.open) return;
    p.showModal();
    const input = p.querySelector("input");
    input.value = "";
    search("");
    input.focus();
  }

  document.addEventListener("DOMContentLoaded", () => {
    if (lang() === "id") applyLang("id");
    window.fitIcons();

    // Language buttons, in the bar and in the menu.
    for (const b of $$("[data-lang]")) b.addEventListener("click", () => {
      const to = lang() === "id" ? "en" : "id";
      store("lang", to === "id" ? "id" : undefined);
      applyLang(to);
    });

    // The bar turns solid once the page moves under it.
    const top = document.getElementById("top");
    const solid = () => top.classList.toggle("solid", scrollY > 24);
    addEventListener("scroll", solid, { passive: true });
    solid();

    // Menu sheet for small screens.
    const menu = document.getElementById("menu");
    const burger = document.querySelector("[data-menu]");
    burger.addEventListener("click", () => { menu.showModal(); burger.setAttribute("aria-expanded", "true"); });
    menu.addEventListener("close", () => burger.setAttribute("aria-expanded", "false"));
    menu.addEventListener("click", (e) => {
      if (e.target === menu || e.target.closest("[data-close]") || e.target.closest("a")) menu.close();
    });
    matchMedia("(min-width: 1180px)").addEventListener("change", (e) => { if (e.matches && menu.open) menu.close(); });

    // Search palette.
    for (const b of $$("[data-search]")) b.addEventListener("click", openPalette);
    const mac = /Mac|iPhone|iPad/.test(navigator.platform);
    for (const k of $$("[data-search] kbd")) k.textContent = mac ? "⌘K" : "Ctrl K";
    const p = document.getElementById("palette");
    const input = p.querySelector("input");
    input.addEventListener("input", () => search(input.value));
    input.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown") { e.preventDefault(); move(1); }
      if (e.key === "ArrowUp") { e.preventDefault(); move(-1); }
      if (e.key === "Enter") {
        const a = $$("#palette-list a")[sel];
        if (a) { e.preventDefault(); p.close(); location.href = a.href; }
      }
    });
    p.addEventListener("click", (e) => {
      if (e.target === p || e.target.closest("[data-close]") || e.target.closest("a")) p.close();
    });
    document.addEventListener("keydown", (e) => {
      const typing = /INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName);
      if ((e.key === "k" || e.key === "K") && (e.metaKey || e.ctrlKey)) { e.preventDefault(); openPalette(); }
      else if (e.key === "/" && !typing) { e.preventDefault(); openPalette(); }
    });

    // Screenshot strip on the home page.
    const strip = document.querySelector(".strip");
    for (const b of $$("[data-strip]")) b.addEventListener("click", () => {
      const step = strip.firstElementChild.getBoundingClientRect().width + 16;
      strip.scrollBy({ left: step * +b.dataset.strip, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
    });
  });
})();
