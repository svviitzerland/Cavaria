// The Download buttons: find the visitor's system and the newest build on GitHub, alphas and betas
// included. Asks the GitHub API (cached for the visit), then the copy the Pages deploy saved in
// releases.json. With neither, the buttons point at the Releases page.
(() => {
  const REPO = "https://github.com/svviitzerland/Cavaria";
  const API = "https://api.github.com/repos/svviitzerland/Cavaria/releases?per_page=5";
  const RELEASES = `${REPO}/releases`;
  const FILES = { windows: "Cavaria-windows.zip", macos: "Cavaria-macos.zip", linux: "Cavaria-linux.tar.gz" };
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

  // The newest published release that has the builds. The API lists the newest first.
  async function newest() {
    const all = await list();
    if (!all) return null;
    for (const r of all) {
      if (r.draft) continue;
      const assets = {};
      for (const a of r.assets || []) {
        for (const [os, file] of Object.entries(FILES)) if (a.name === file) assets[os] = a.browser_download_url;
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

  window.cavariaDownload = { detect, newest, label, FILES, NAMES, RELEASES };

  // ---- The hero button and the download card on the home page.
  let found;
  async function paint() {
    const os = detect();
    if (found === undefined) found = await newest();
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
      const url = found && (os ? found.assets[os] : null);
      el.href = url || (found ? found.page : RELEASES);
      b.textContent = os
        ? T(`Unduh untuk ${NAMES[os]}`, `Download for ${NAMES[os]}`)
        : T("Unduh", "Download");
      s.textContent = found ? label(found.tag) : T("Segera hadir", "Coming soon");
      if (ico && os) {
        ico.src = `img/os/${os}.png`;
        ico.hidden = false;
        el.querySelector("svg")?.setAttribute("hidden", "");
      }
    }
    for (const el of $$("[data-dl-os]")) {
      const url = found && found.assets[el.dataset.dlOs];
      el.href = url || RELEASES;
    }
    for (const el of $$("[data-dl-version]")) {
      el.textContent = found ? label(found.tag) : T("Segera hadir", "Coming soon");
    }
    go(os);
  }

  // ---- download.html?os=windows: start the download, and keep every choice on screen as a fallback.
  let sent = false;
  function go(detected) {
    const box = document.querySelector("[data-dl-go]");
    if (!box) return;
    const asked = new URLSearchParams(location.search).get("os");
    const os = FILES[asked] ? asked : FILES[detected] ? detected : null;
    const title = box.querySelector("h1");
    const line = box.querySelector("[data-dl-line]");
    for (const el of $$("[data-dl-os]")) el.classList.toggle("gold", el.dataset.dlOs === os);
    const url = found && os && found.assets[os];
    if (url) {
      title.textContent = T(`Mengunduh Cavaria untuk ${NAMES[os]}`, `Downloading Cavaria for ${NAMES[os]}`);
      line.textContent = T(`Versi ${label(found.tag)}. Kalau unduhan tidak mulai, pilih di bawah.`,
        `Version ${label(found.tag)}. If it does not start, pick one below.`);
      if (!sent) {
        sent = true;
        setTimeout(() => { location.href = url; }, 400);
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
