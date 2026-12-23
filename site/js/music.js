// The four pieces of music on the start page. A file is fetched only when somebody presses play.
(() => {
  let now = null;
  // The film brings its own music: one of the two is silent.
  const film = document.querySelector(".film video");
  film?.addEventListener("play", () => now?.pause());
  for (const li of document.querySelectorAll("[data-piece]")) {
    const btn = li.querySelector("button");
    const bar = li.querySelector("input");
    let a = null;
    let held = false;
    const show = () => {
      const on = !!a && !a.paused && !a.ended;
      btn.setAttribute("aria-pressed", String(on));
      li.classList.toggle("on", on);
    };
    const paint = () => bar.style.setProperty("--at", `${bar.value / 10}%`);
    function load() {
      a = new Audio(li.dataset.piece);
      a.addEventListener("loadedmetadata", () => { bar.disabled = false; });
      a.addEventListener("timeupdate", () => {
        if (held || !a.duration) return;
        bar.value = (1000 * a.currentTime) / a.duration;
        paint();
      });
      a.addEventListener("ended", () => { a.currentTime = 0; });
      for (const e of ["play", "pause", "ended"]) a.addEventListener(e, show);
    }
    btn.addEventListener("click", () => {
      if (!a) load();
      if (!a.paused) { a.pause(); return; }
      if (now && now !== a) now.pause();
      film?.pause();
      now = a;
      a.play().catch(show);
    });
    bar.addEventListener("input", () => { held = true; paint(); });
    bar.addEventListener("change", () => {
      held = false;
      if (a && a.duration) a.currentTime = (bar.value / 1000) * a.duration;
    });
  }
})();
