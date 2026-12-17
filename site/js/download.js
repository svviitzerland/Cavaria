// The Download buttons: find the visitor's system (and Mac chip) and the newest build on GitHub,
// alphas and betas included. Asks the GitHub API (cached for the visit), then the copy the Pages
// deploy saved in releases.json. With neither, the buttons point at the Releases page.
(() => {
  const REPO = "https://github.com/svviitzerland/Cavaria";
  const API = "https://api.github.com/repos/svviitzerland/Cavaria/releases?per_page=30";
  const RELEASES = `${REPO}/releases`;
  // Every build, with its file names newest first. The older names keep older releases working.
  const BUILDS = {
    windows: { os: "windows", files: ["Cavaria-windows-x64.exe", "Cavaria-windows.zip"] },
    "mac-arm": { os: "macos", chip: "Apple silicon", files: ["Cavaria-macos-apple-silicon.dmg", "Cavaria-macos.zip"] },
    "mac-intel": { os: "macos", chip: "Intel", files: ["Cavaria-macos-intel.dmg", "Cavaria-macos.zip"] },
    linux: { os: "linux", chip: "x86_64", files: ["Cavaria-linux-x86_64.AppImage", "Cavaria-linux.tar.gz"] },
    "linux-arm": { os: "linux", chip: "ARM", files: ["Cavaria-linux-arm64.AppImage"] },
  };
  // A system on its own means its usual build.
  const MAIN = { windows: "windows", macos: "mac-arm", linux: "linux" };
  const NAMES = { windows: "Windows", macos: "macOS", linux: "Linux" };
  const KEY = "cavaria-releases";
  const T = (id, en) => (window.T ? window.T(id, en) : en);
  const $$ = (s) => [...document.querySelectorAll(s)];

  function detect() {
    const nav = navigator;
    const ua = (nav.userAgent || "").toLowerCase();
    const plat = ((nav.userAgentData && nav.userAgentData.platform) || nav.platform || "").toLowerCase();
    if ((nav.userAgentData && nav.userAgentData.mobile) || /android|iphone|ipad|ipod|mobile/.test(ua)) return "mobile";
    // iPads ask for the desktop site and say "Mac". Only they have a touch screen.
    if (/mac/.test(plat) && nav.maxTouchPoints > 1) return "mobile";
    if (/win/.test(plat) || /windows/.test(ua)) return "windows";
    if (/mac/.test(plat) || /mac os/.test(ua)) return "macos";
    if (/cros/.test(plat + ua)) return null;
    if (/linux|x11|bsd/.test(plat + ua)) return "linux";
    return null;
  }

  // "arm", "x86" or null when the browser will not say. Chrome and Edge answer directly. Others
  // give the graphics chip's name: "Apple M2" is Apple silicon, Intel or AMD graphics is Intel.
  // Safari says only "Apple GPU" on every Mac, so there the visitor picks.
  async function arch() {
    try {
      const d = navigator.userAgentData;
      if (d && d.getHighEntropyValues) {
        const v = await d.getHighEntropyValues(["architecture"]);
        if (v.architecture === "arm" || v.architecture === "x86") return v.architecture;
      }
    } catch (e) {}
    if (/aarch64|arm64|armv8/i.test(navigator.userAgent || "")) return "arm";
    try {
      const gl = document.createElement("canvas").getContext("webgl");
      const ext = gl && gl.getExtension("WEBGL_debug_renderer_info");
      const name = gl ? String(gl.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER)) : "";
      if (/apple m\d/i.test(name)) return "arm";
      if (/intel|amd|radeon|nvidia/i.test(name)) return "x86";
    } catch (e) {}
    return null;
  }

  // The visitor's build, and whether we are sure of it.
  async function machine() {
    const os = detect();
    if (!MAIN[os]) return { os, build: null, sure: false };
    if (os === "windows") return { os, build: "windows", sure: true };
    const a = await arch();
    if (os === "macos") return { os, build: a === "x86" ? "mac-intel" : "mac-arm", sure: a !== null };
    return { os, build: a === "arm" ? "linux-arm" : "linux", sure: true };
  }

  async function list() {
    try {
      const hit = JSON.parse(sessionStorage.getItem(KEY) || "null");
      if (hit && Date.now() - hit.at < 10 * 60 * 1000) return hit.list;
    } catch (e) {}
    for (const url of [API, "releases.json"]) {
      try {
        const r = await fetch(url, { headers: url === API ? { Accept: "application/vnd.github+json" } : {} });
        if (!r.ok) continue;
        const data = await r.json();
        if (!Array.isArray(data)) continue;
        try { sessionStorage.setItem(KEY, JSON.stringify({ at: Date.now(), list: data })); } catch (e) {}
        return data;
      } catch (e) {}
    }
    return null;
  }

  // The newest stable release that has the builds. The API lists the newest first. Alpha and beta
  // builds are left to the Releases page, so the big button always gives the safe one.
  // assets: build -> { url, file }.
  async function newest() {
    const all = await list();
    if (!all) return null;
    for (const r of all) {
      if (r.draft || r.prerelease) continue;
      const by = {};
      for (const a of r.assets || []) by[a.name] = a.browser_download_url;
      const assets = {};
      for (const [key, b] of Object.entries(BUILDS)) {
        const file = b.files.find((f) => by[f]);
        if (file) assets[key] = { url: by[file], file };
      }
      if (Object.keys(assets).length) return { tag: r.tag_name, page: r.html_url || RELEASES, assets };
    }
    return null;
  }

  // "v0.1.0-alpha.2" reads "0.1.0 Alpha 2".
  function label(tag) {
    const m = /^v?(\d+\.\d+\.\d+)(?:-(alpha|beta)\.?(\d+)?)?/.exec(tag || "");
    if (!m) return tag || "";
    if (!m[2]) return m[1];
    const word = m[2] === "alpha" ? "Alpha" : "Beta";
    return `${m[1]} ${word}${m[3] ? ` ${m[3]}` : ""}`;
  }

  // ".exe", ".dmg", ".AppImage", or ".zip" for an older release.
  const ext = (file) => (/\.tar\.gz$/.test(file) ? ".tar.gz" : (/\.[^.]+$/.exec(file) || [""])[0]);
  // Both Mac builds are one universal app in older releases: then there is nothing to choose.
  const oneMac = (f) => f && f.assets["mac-arm"] && f.assets["mac-intel"] &&
    f.assets["mac-arm"].file === f.assets["mac-intel"].file;

  window.cavariaDownload = { detect, arch, machine, newest, label, BUILDS, NAMES, RELEASES };

  // ---- The hero button and the download card on the home page.
  let found;
  let me;
  async function paint() {
    if (me === undefined) me = await machine();
    if (found === undefined) found = await newest();
    const { os, build } = me;
    for (const el of $$("[data-dl-main]")) {
      const b = el.querySelector("b");
      const s = el.querySelector("small");
      const ico = el.querySelector("img.os");
      if (os === "mobile") {
        b.textContent = T("Tersedia untuk PC", "Available on PC");
        s.textContent = T("Windows, macOS, Linux", "Windows, macOS, Linux");
        el.href = RELEASES;
        continue;
      }
      const a = found && build ? found.assets[build] : null;
      el.href = a ? a.url : found ? found.page : RELEASES;
      b.textContent = NAMES[os]
        ? T(`Unduh untuk ${NAMES[os]}`, `Download for ${NAMES[os]}`)
        : T("Unduh", "Download");
      const chip = os === "macos" && !oneMac(found) ? `${BUILDS[build].chip} · ` : "";
      s.textContent = found ? chip + label(found.tag) : T("Segera hadir", "Coming soon");
      if (ico && NAMES[os]) {
        ico.src = `img/os/${os}.png`;
        ico.hidden = false;
        el.querySelector("svg")?.setAttribute("hidden", "");
      }
    }
    // Under the hero button on a Mac: the other chip, one click away.
    for (const el of $$("[data-dl-chips]")) {
      el.hidden = !(os === "macos" && found && found.assets["mac-arm"] && !oneMac(found));
      for (const a of el.querySelectorAll("[data-dl-build]")) {
        a.classList.toggle("on", a.dataset.dlBuild === build);
      }
    }
    for (const el of $$("[data-dl-build]")) {
      const a = found && found.assets[el.dataset.dlBuild];
      el.href = a ? a.url : found ? found.page : RELEASES;
      // A build the newest release does not have (Linux ARM before it existed) is hidden.
      if (el.classList.contains("os-btn")) el.hidden = Boolean(found) && !a;
      const s = el.querySelector("small[data-dl-ext]");
      if (s && a) s.textContent = `${BUILDS[el.dataset.dlBuild].chip || ""} ${ext(a.file)}`.trim();
    }
    for (const el of $$("[data-dl-version]")) {
      el.textContent = found ? label(found.tag) : T("Segera hadir", "Coming soon");
    }
    go();
  }

  // ---- download.html?os=windows: start the download, and keep every choice on screen as a fallback.
  // ?os= takes a system (windows, macos, linux) or one build (mac-arm, mac-intel, linux-arm).
  let sent = false;
  function go() {
    const box = document.querySelector("[data-dl-go]");
    if (!box) return;
    const asked = new URLSearchParams(location.search).get("os");
    let build = null;
    let sure = false;
    if (BUILDS[asked]) {
      [build, sure] = [asked, true];
    } else if (MAIN[asked] || MAIN[me.os]) {
      const os = MAIN[asked] ? asked : me.os;
      // The detected chip counts only on the visitor's own system.
      [build, sure] = me.os === os ? [me.build, me.sure] : [MAIN[os], os !== "macos"];
    }
    const mac = build && BUILDS[build].os === "macos" && !sure && !oneMac(found);
    for (const el of $$(".os-row [data-dl-build]")) {
      const b = el.dataset.dlBuild;
      el.classList.toggle("gold", mac ? BUILDS[b].os === "macos" : b === build);
    }
    const title = box.querySelector("h1");
    const line = box.querySelector("[data-dl-line]");
    const a = found && build && found.assets[build];
    if (mac && found) {
      title.textContent = T("Pilih Mac kamu", "Pick your Mac");
      line.textContent = T("Mac sejak akhir 2020 memakai Apple silicon (M1 dan lebih baru). Mac lama memakai Intel. Lihat menu Apple, About This Mac.",
        "Macs from late 2020 on have Apple silicon (M1 and newer). Older Macs have Intel. The Apple menu, About This Mac, says which.");
    } else if (a) {
      const name = NAMES[BUILDS[build].os] + (BUILDS[build].chip && !oneMac(found) && build !== "linux" ? ` (${BUILDS[build].chip})` : "");
      title.textContent = T(`Mengunduh Cavaria untuk ${name}`, `Downloading Cavaria for ${name}`);
      line.textContent = T(`Versi ${label(found.tag)}. Kalau unduhan tidak mulai, pilih di bawah.`,
        `Version ${label(found.tag)}. If it does not start, pick one below.`);
      if (!sent) {
        sent = true;
        setTimeout(() => { location.href = a.url; }, 400);
      }
    } else if (found) {
      title.textContent = T("Pilih sistemmu", "Pick your system");
      line.textContent = T(`Versi terbaru: ${label(found.tag)}.`, `Newest version: ${label(found.tag)}.`);
    } else {
      title.textContent = T("Segera hadir", "Coming soon");
      line.textContent = T("Belum ada versi yang dirilis. Pantau halaman Releases.", "No build is out yet. Watch the Releases page.");
    }
  }

  const start = () => { paint(); document.addEventListener("lang", () => paint()); };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();
