// The rail on the right: one icon for every part of the page. The icons nearest
// to the pointer come out like a wave; press one to go there. On a phone it lies
// along the bottom: slide a thumb over it, and let go on the part to go to.
(() => {
  "use strict";
  const words = JSON.parse(document.getElementById("words").textContent).rail;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  // the same width as in style.css
  const low = matchMedia("(max-width: 760px)");
  // name, icon (24 by 24, drawn with lines) and how far into the part to land:
  // where there is something to see.
  const PARTS = [
    ["start", "M4 11 12 4l8 7M6 9.5V20h12V9.5M10 20v-5h4v5"],
    ["plays", "M7 9.5v2.5M17 9.5v2.5M7.5 15.5a6 6 0 0 0 9 0M12 3v1.5M5 4l1 1.3M19 4l-1 1.3", 0.03],
    ["focus", "M12 8v5l3 2M9.5 2.5h5M12 5.5a8 8 0 1 0 0 16 8 8 0 0 0 0-16", 0.05],
    ["water", "M12 3s6.5 6.6 6.5 11.2a6.5 6.5 0 0 1-13 0C5.5 9.6 12 3 12 3"],
    ["shelf", "M3.5 13.5h5l1.5 3h4l1.5-3h5M3.5 13.5V19h17v-5.5L18 7M3.5 13.5 6 7M12 3v7M9 7.5l3 3 3-3", 0.1],
    ["music", "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0M19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0", 0.05],
    ["code", "M5 8h14v11H5zM12 8V4M9.5 12.5v2M14.5 12.5v2M2.5 12v3M21.5 12v3", 0.1],
    ["team", "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7M2.5 20a6.5 6.5 0 0 1 13 0M16 4.5a3.5 3.5 0 0 1 0 6M18 14.5a6.5 6.5 0 0 1 3.5 5.5", 0.6],
    ["battery", "M3 8h15v9H3zM21 11v3M6 11v3M9 11v3", 0.3],
    ["taskbar", "M3 5h18v14H3zM3 15h18M7 17h.01M11 17h2M17 17h.01", 0.22],
    ["aside", "M4 5h16M12 20V10M8 14l4-4 4 4"],
    ["yours", "M12 3.5a8.5 8.5 0 1 0 0 17c1.6 0 2-1 1.6-2-.6-1.5.3-2.8 1.9-2.800h2A3 3 0 0 0 20.5 12c0-4.7-3.8-8.5-8.5-8.5M8 11v.01M11 7.5v.01M15.5 8.5v.01"],
    ["film", "M3.5 5.5h17v13h-17zM10 9.200v5.6l4.800-2.800z"],
    ["faq", "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18M9.5 9.5a2.5 2.5 0 1 1 3.6 2.200c-.8.4-1.1.9-1.1 1.800M12 16.800v.01"],
    ["end", "M12 4v11M7.5 11l4.5 4.5 4.5-4.5M5 20h14"],
  ];

  const nav = document.createElement("nav");
  nav.className = "rail";
  nav.setAttribute("aria-label", words.label);
  nav.style.setProperty("--n", PARTS.length);
  let slid = false;
  const items = PARTS.map(([name, icon, far = 0]) => {
    // A scene, or a part of the reading page under its heading.
    const scene = document.querySelector(`.scene[data-scene="${name}"]`);
    const part = scene || document.getElementById(name).closest(".band");
    part.id ||= `part-${name}`;
    const link = document.createElement("a");
    link.href = `#${part.id}`;
    link.innerHTML = `<span class="pop"><i><svg viewBox="0 0 24 24" aria-hidden="true"><path d="${icon}"/></svg></i><b></b></span>`;
    link.querySelector("b").textContent = words[name];
    nav.append(link);
    const go = () => {
      const r = part.getBoundingClientRect();
      const into = scene ? Math.max(r.height - innerHeight, 0) * far : -innerHeight * 0.18;
      scrollTo({ top: scrollY + r.top + into, behavior: calm.matches ? "auto" : "smooth" });
    };
    link.addEventListener("click", (e) => {
      if (e.ctrlKey || e.metaKey || e.shiftKey) return;
      e.preventDefault();
      // The thumb that let go already went there.
      if (slid && e.detail) return;
      go();
      // With the keyboard, Tab goes on from there.
      if (!e.detail) {
        part.tabIndex = -1;
        part.focus({ preventScroll: true });
      }
    });
    return { link, go, part, pop: link.firstChild, dot: link.querySelector("i"), name: link.querySelector("b") };
  });
  document.querySelector(".top").after(nav);

  // ---------- the wave ----------
  let cell = 46;
  let y = 0; // where its crest is, and where it is going
  let to = 0;
  let out = 0; // how far it has come out: 0 to 1
  let inside = false;
  let last = 0;
  let running = false;
  const REACH = 78;

  // Along the bottom: the icon rises clear of the thumb, and its neighbours make
  // room without leaving the bar.
  function drawLow() {
    const rest = cell / 58;
    items.forEach(({ pop, dot, name }, i) => {
      const d = ((i + 0.5) * cell - y) / cell;
      const on = calm.matches ? 0 : out;
      const near = on * Math.exp(-d * d);
      const x = on * 0.75 * cell * d * Math.exp(-((d / 2.2) ** 2));
      pop.style.transform = `translate(${x.toFixed(2)}px, ${(-64 * near).toFixed(2)}px)`;
      dot.style.transform = `scale(${(rest + (1 - rest) * near).toFixed(3)})`;
      if (!items[i].link.classList.contains("near")) return;
      // The name stays on the screen, also at the ends.
      const mid = innerWidth / 2 + (i + 0.5 - items.length / 2) * cell + x;
      const half = name.offsetWidth / 2 + 10;
      name.style.translate = `calc(-50% + ${(Math.min(Math.max(mid, half), innerWidth - half) - mid).toFixed(1)}px) 0`;
    });
  }
  function draw() {
    if (low.matches) return drawLow();
    const size = cell / 46;
    items.forEach(({ pop, dot }, i) => {
      const d = (i + 0.5) * cell - y;
      const near = calm.matches ? 0 : out * Math.exp(-((d / (REACH * size)) ** 2));
      const away = calm.matches ? 0 : out * 19 * size * Math.tanh(d / (64 * size));
      pop.style.transform = `translate(${(-28 * size * near).toFixed(2)}px, ${away.toFixed(2)}px)`;
      dot.style.transform = `scale(${(size * (0.68 + 0.32 * near)).toFixed(3)})`;
    });
  }
  function step(ms) {
    const dt = Math.min((ms - last) / 1000, 0.033);
    last = ms;
    const goal = inside ? 1 : 0;
    out += (goal - out) * (1 - Math.exp(-dt * (inside ? 14 : 10)));
    y += (to - y) * (1 - Math.exp(-dt * 24));
    running = Math.abs(goal - out) > 0.002 || Math.abs(to - y) > 0.1;
    if (!running) [out, y] = [goal, to];
    draw();
    if (running) requestAnimationFrame(step);
  }
  function wave(at) {
    inside = at !== null;
    if (inside) {
      to = at;
      if (out < 0.02) y = at;
      const near = Math.min(Math.max(Math.floor(at / cell), 0), items.length - 1);
      items.forEach((it, i) => it.link.classList.toggle("near", i === near));
    } else {
      for (const it of items) it.link.classList.remove("near");
    }
    nav.classList.toggle("open", inside);
    if (running) return;
    running = true;
    last = performance.now();
    requestAnimationFrame(step);
  }
  const follow = (e) => {
    const r = nav.getBoundingClientRect();
    wave(low.matches ? Math.min(Math.max(e.clientX - r.left, 0), r.width - 1) : e.clientY - r.top);
  };
  nav.addEventListener("pointerdown", () => { slid = false; });
  nav.addEventListener("pointerup", (e) => {
    if (!low.matches || e.pointerType === "mouse") return;
    slid = true;
    items.find((it) => it.link.classList.contains("near"))?.go();
    wave(null);
  });
  // A thumb that rests on an icon wants its name, not the browser's menu.
  nav.addEventListener("contextmenu", (e) => { if (low.matches) e.preventDefault(); });
  nav.addEventListener("pointerenter", follow);
  nav.addEventListener("pointermove", follow);
  nav.addEventListener("pointerleave", () => wave(null));
  nav.addEventListener("pointercancel", () => wave(null));
  nav.addEventListener("focusin", (e) => {
    const i = items.findIndex((it) => it.link === e.target);
    if (i >= 0 && e.target.matches(":focus-visible")) wave((i + 0.5) * cell);
  });
  nav.addEventListener("focusout", (e) => {
    if (!nav.contains(e.relatedTarget) && !nav.matches(":hover")) wave(null);
  });

  // ---------- where you are ----------
  let here = null;
  let waiting = false;
  function look() {
    waiting = false;
    const mid = innerHeight / 2;
    let now = items[0];
    for (const it of items) if (it.part.getBoundingClientRect().top <= mid) now = it;
    if (now === here) return;
    here?.link.removeAttribute("aria-current");
    now.link.setAttribute("aria-current", "true");
    here = now;
  }
  addEventListener("scroll", () => {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(look);
  }, { passive: true });
  const measure = () => {
    for (const it of items) it.name.style.translate = "";
    cell = (low.matches ? nav.offsetWidth : nav.offsetHeight) / items.length || 46;
    draw();
    look();
  };
  addEventListener("resize", measure);
  calm.addEventListener("change", draw);
  measure();
})();
