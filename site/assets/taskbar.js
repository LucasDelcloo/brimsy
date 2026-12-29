// The taskbar that moves into the notch: its icons fly up one by one, a panel
// opens around them, and it slides from one part to the next. Whoever uses this
// says how far it is; the icons go there from wherever they are.
(() => {
  "use strict";
  const { Spring } = Brimsy;
  // 24 by 24, as in the app (app/src/icons.rs): drawn with lines, or filled.
  const WAVES = "M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z";
  const ICONS = {
    start: "f:M4.5 3.5h6a.75.75 0 0 1 .75.75v7h-7.5v-7a.75.75 0 0 1 .75-.75zM12.75 3.5h6.75a.75.75 0 0 1 .75.75v7h-7.5zM3.75 12.75h7.5v7.5H4.5a.75.75 0 0 1-.75-.75zM12.75 12.75h7.5v6.75a.75.75 0 0 1-.75.75h-6.75z",
    search: "M4 10.5a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0-13 0M15.3 15.3 20 20",
    wifi: "M3.5 9.5a12.5 12.5 0 0 1 17 0M6.5 13a8 8 0 0 1 11 0M9.5 16.3a3.8 3.8 0 0 1 5 0M12 19.5v.01",
    bluetooth: "M7 7.5l10 9L12 21V3l5 4.5-10 9",
    volume: `${WAVES}M15 9a4 4 0 0 1 0 6M17.8 6.5a7.5 7.5 0 0 1 0 11`,
    mute: `${WAVES}M16 9.5l5 5M21 9.5l-5 5`,
    battery: "M4.5 7h12A1.5 1.5 0 0 1 18 8.5v7a1.5 1.5 0 0 1-1.5 1.5h-12A1.5 1.5 0 0 1 3 15.5v-7A1.5 1.5 0 0 1 4.5 7zM21 10.5v3",
    bell: "M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15zM10 20.5a2 2 0 0 0 4 0",
    moon: "M20 14.3A8.4 8.4 0 0 1 9.7 4a8.4 8.4 0 1 0 10.3 10.3z",
    sun: "M8 12a4 4 0 1 0 8 0a4 4 0 1 0-8 0M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4",
    leaf: "M19.5 4.5c0 9-4 13-9.5 13-3 0-5-2-5-5 0-5.5 5.5-8 14.5-8zM4.5 20c1.5-4 4-7 8-9.5",
    phones: "M4 18v-5a8 8 0 0 1 16 0v5M4 15.5A1.5 1.5 0 0 1 5.5 14H7a1 1 0 0 1 1 1v4.5a1 1 0 0 1-1 1H5.5A1.5 1.5 0 0 1 4 19zM20 15.5a1.5 1.5 0 0 0-1.5-1.5H17a1 1 0 0 0-1 1v4.5a1 1 0 0 0 1 1h1.5A1.5 1.5 0 0 0 20 19z",
    check: "M5 12.5l4.5 4.5L19 7.5",
  };
  const icon = (name) => {
    const d = ICONS[name];
    return `<svg viewBox="0 0 24 24" aria-hidden="true"${d.startsWith("f:") ? ' class="full"' : ""}><path d="${d.replace("f:", "")}"/></svg>`;
  };
  const SLOTS = ["start", "search", "wifi", "volume", "battery", "clock", "bell"];
  const NOTES = [["#ff8a3d", "Mail", "Sam sent you the photos"], ["#36b46c", "Chat", "Are we still on for eight?"], ["#5aaeff", "Snips", "Screenshot saved"]];

  Brimsy.Taskbar = class {
    // `names`: what the five panels are called. `pick(i)`: someone wants panel i.
    constructor(root, words, names, still, pick) {
      this.root = root;
      this.still = still;
      this.on = false;
      this.open = false;
      this.at = 0;
      const lang = document.documentElement.lang;
      const now = new Date();
      const as = (options) => new Intl.DateTimeFormat(lang, options);
      const time = (d) => as({ hour: "2-digit", minute: "2-digit" }).format(d);
      const flip = (name, label, sub, on, mark = icon(name)) =>
        `<button type="button" class="flip" data-flip="${name}" aria-pressed="${on}">${mark}<b>${label}</b>${sub ? `<span lang="en">${sub}</span>` : ""}</button>`;
      const slide = (name, label, value) => `<label class="slide">${icon(name)}<input type="range" min="0" max="100" value="${value}" data-slide="${name}" aria-label="${label}"></label>`;
      // This month, from Monday on.
      const first = new Date(now.getFullYear(), now.getMonth(), 1);
      const lead = (first.getDay() + 6) % 7, days = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
      const week = Array.from({ length: 7 }, (_, i) => `<i>${as({ weekday: "narrow" }).format(new Date(2024, 0, i + 1))}</i>`);
      const month = Array.from({ length: days }, (_, i) => `<span${i ? "" : ` style="grid-column:${lead + 1}"`}${i + 1 === now.getDate() ? ' class="today"' : ""}>${i + 1}</span>`);
      const panels = [
        `<div class="two">${flip("wifi", "Wi-Fi", "Home", true)}${flip("bluetooth", "Bluetooth", "Headphones", true)}</div>
         <ul class="rows" lang="en"><li class="mine">${icon("wifi")}Home${icon("check")}</li><li>${icon("wifi")}Paper Lantern Café</li><li>${icon("wifi")}Library</li></ul>`,
        `${slide("volume", words.volume, 60)}${slide("sun", words.bright, 100)}
         <div class="two">${flip("speakers", words.speakers, "", true, icon("volume"))}${flip("phones", words.phones, "", false)}</div>`,
        `<p class="charge"><b>82 %</b><span>${words.left}</span></p><i class="cell"><i></i></i>${flip("leaf", words.saver, "", false)}`,
        `<div class="month"><p>${as({ month: "long", year: "numeric" }).format(now)}</p><div>${week.join("")}${month.join("")}</div></div>
         <ul class="rows events" lang="en"><li style="--c:#5aaeff">12:30<b>Lunch with Sam</b></li><li style="--c:#ff85bc">18:00<b>Piano lesson</b></li></ul>`,
        `<ul class="notes" lang="en">${NOTES.map(([c, app, text]) => `<li style="--c:${c}"><b>${app}</b><span>${text}</span></li>`).join("")}</ul>${flip("moon", words.dnd, "", false)}`,
      ];
      const inside = { start: icon("start"), search: `${icon("search")}<span>${words.search}</span>`, wifi: icon("wifi"), volume: icon("volume"), battery: icon("battery"), clock: time(now), bell: icon("bell") };
      const places = SLOTS.map((s) => `<span class="slot ${s}"></span>`).join("");
      root.innerHTML = `<i class="dim"></i><div class="bar">${places}</div>
        <div class="sheet"><i class="ear"></i><i class="ear"></i><div class="panel"><div class="row">${places}</div><div class="track">${panels.map((p, i) => `<section aria-label="${names[i]}">${p}</section>`).join("")}</div></div></div>
        ${SLOTS.map((s, i) => (i < 2 ? `<span class="fly ${s}" aria-hidden="true">${inside[s]}</span>` : `<button type="button" class="fly ${s}" aria-label="${names[i - 2]}">${inside[s]}</button>`)).join("")}`;
      const all = (q) => [...root.querySelectorAll(q)];
      [this.panel] = all(".panel");
      [this.track] = all(".track");
      this.pages = all(".track > section");
      this.from = all(".bar .slot");
      this.into = all(".row .slot");
      this.flyers = all(".fly").map((el) => ({ el, v: new Spring(0, 95, 15.5) }));
      this.flyers.slice(2).forEach((f, i) => f.el.addEventListener("click", () => pick(i)));

      // What you switch, you see: on its icon in the row, and on the page.
      const mark = (slot, name) => (this.flyers[SLOTS.indexOf(slot)].el.innerHTML = icon(name));
      root.addEventListener("click", (e) => {
        const b = e.target.closest(".flip");
        if (!b) return;
        const { flip: name } = b.dataset, on = b.getAttribute("aria-pressed") !== "true";
        const pair = { speakers: "phones", phones: "speakers" }[name];
        if (pair && !on) return;
        b.setAttribute("aria-pressed", String(on));
        if (pair) root.querySelector(`[data-flip="${pair}"]`).setAttribute("aria-pressed", "false");
        root.classList.toggle(`is-${name}`, on);
        if (name === "moon") mark("bell", on ? "moon" : "bell");
      });
      root.classList.add("is-wifi");
      root.addEventListener("input", (e) => {
        const { slide: name } = e.target.dataset, v = +e.target.value;
        if (name === "volume") mark("volume", v ? "volume" : "mute");
        else root.style.setProperty("--dim", ((100 - v) * 0.006).toFixed(3));
      });

      // Sideways, as with two fingers in the app.
      const step = (way) => pick(Math.min(Math.max(this.at + way, 0), panels.length - 1));
      let down = null, rolled = 0, rest = 0;
      this.panel.addEventListener("pointerdown", (e) => (down = e.target.matches("input") ? null : e.clientX));
      addEventListener("pointerup", (e) => {
        if (down !== null && Math.abs(e.clientX - down) > 40) step(e.clientX < down ? 1 : -1);
        down = null;
      });
      this.panel.addEventListener("wheel", (e) => {
        if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
        e.preventDefault();
        if (e.timeStamp - rest < 420) return;
        rolled += e.deltaX;
        if (Math.abs(rolled) < 50) return;
        step(Math.sign(rolled));
        [rolled, rest] = [0, e.timeStamp];
      }, { passive: false });

      new ResizeObserver(() => this.measure()).observe(root);
      this.measure();
      this.show(false, 0, 0);
    }
    measure() {
      const spot = (el, box, top) => [box + el.offsetLeft + el.offsetWidth / 2, top + el.offsetTop + el.offsetHeight / 2];
      const bar = this.from[0].parentElement, row = this.into[0].parentElement;
      const sheet = this.panel.parentElement;
      for (const [i, f] of this.flyers.entries()) {
        f.a = spot(this.from[i], bar.offsetLeft, bar.offsetTop);
        f.b = spot(this.into[i], sheet.offsetLeft + row.offsetLeft, row.offsetTop);
        f.w = f.el.offsetWidth / 2;
        f.h = f.el.offsetHeight / 2;
      }
      this.draw();
    }
    // `on`: this is the part of the page you are at. `up`: how many icons have
    // left the bar. `at`: the panel that shows.
    show(on, up, at) {
      const { root } = this;
      if (on) this.flyers.forEach((f, i) => (f.v.to = i < up ? 1 : 0));
      const open = on && up > 0;
      if (on !== this.on || !this.drawn) root.classList.toggle("on", on);
      if (open !== this.open || !this.drawn) {
        root.classList.toggle("up", open);
        this.panel.inert = !open;
      }
      if (at !== this.at || !this.drawn) {
        this.track.style.transform = `translateX(${-100 * at}%)`;
        this.pages.forEach((p, i) => (p.inert = i !== at));
        this.flyers.slice(2).forEach((f, i) => f.el.setAttribute("aria-pressed", String(i === at)));
      }
      Object.assign(this, { on, open, at, drawn: true });
      for (const f of this.flyers) f.el.inert = !open;
      this.go();
    }
    go() {
      if (this.running) return;
      this.running = true;
      let last = performance.now();
      const frame = (ms) => {
        const dt = Math.min((ms - last) / 1000, 0.033);
        last = ms;
        this.running = false;
        for (const { v } of this.flyers) {
          if (this.still) [v.v, v.speed] = [v.to, 0];
          else v.step(dt);
          if (Math.abs(v.to - v.v) > 0.0005 || Math.abs(v.speed) > 0.005) this.running = true;
          else [v.v, v.speed] = [v.to, 0];
        }
        this.draw();
        if (this.running) requestAnimationFrame(frame);
      };
      requestAnimationFrame(frame);
    }
    // Up first, and sideways on the way; longer the faster it goes.
    draw() {
      for (const { el, v, a, b, w, h } of this.flyers) {
        const t = v.v, side = t <= 0 ? 0 : t >= 1 ? 1 : t * t * (3 - 2 * t);
        const pull = Math.min(Math.abs(v.speed) * 0.07, 0.3);
        el.style.transform = `translate(${(a[0] + (b[0] - a[0]) * side - w).toFixed(2)}px, ${(a[1] + (b[1] - a[1]) * t - h).toFixed(2)}px) scale(${(1 - pull / 2).toFixed(3)}, ${(1 + pull).toFixed(3)})`;
      }
    }
  };
})();
