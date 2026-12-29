// The demo: the page scrolls by itself, presses its own buttons and plays its
// own music. It uses what is on the page as a visitor would, and stops as soon
// as the visitor scrolls, presses something or hits a key.
(() => {
  "use strict";
  const $ = (id) => document.getElementById(id);
  const all = JSON.parse($("words").textContent);
  const words = all.demo;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const STOP = Symbol("stop");
  const start = $("demo");
  // What the scenes sound like that have no part of their own in the music.
  const SOUND = { plays: "water", taskbar: "aside" };
  const smooth = (k) => (1 - Math.cos(Math.PI * k)) / 2;
  const even = (k) => k;

  const make = (tag, name, html) => {
    const el = document.createElement(tag);
    el.className = name;
    el.innerHTML = html;
    return el;
  };
  const hand = make("div", "hand", '<svg viewBox="0 0 24 24"><path d="M5 2.5v17l4.5-4.2 2.9 6.4 3.1-1.4-2.9-6.2h6.2z"/></svg>');
  hand.setAttribute("aria-hidden", "true");
  const bar = make("div", "demo-bar", `<button type="button" class="demo-stop"></button><button type="button" class="demo-sound"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/><path class="waves" d="M15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11"/><path class="cross" d="M16 9.5l5 5M21 9.5l-5 5"/></svg></button><input type="range" min="0" max="100" step="5" value="100"><i></i>`);
  bar.setAttribute("role", "group");
  bar.setAttribute("aria-label", words.label);
  bar.hidden = hand.hidden = true;
  document.body.append(hand, bar);
  const [stopper, sounder, volume, line] = bar.children;
  volume.setAttribute("aria-label", words.volume);

  let run = null; // the showing that is on
  let tune = null;
  let quiet = false;
  let ended = false;
  const at = { x: 0, y: 0 };

  // Everything runs on the frames of the page, so a hidden tab waits.
  // With a moment of the music, `till`, it ends exactly there.
  const over = (secs, fn = () => {}, till) =>
    new Promise((ok, no) => {
      const mine = run;
      let t = 0;
      let last = performance.now();
      const from = tune?.now();
      const frame = (ms) => {
        if (run !== mine) return no(STOP);
        t += Math.min(Math.max(ms - last, 0) / 1000, 0.05);
        last = ms;
        // A sound device that stands still does not hold up the demo.
        const heard = till && t < till - from + 0.5;
        const k = Math.min(heard ? (tune.now() - from) / (till - from) : t / secs, 1);
        fn(k);
        if (k < 1) requestAnimationFrame(frame);
        else ok();
      };
      requestAnimationFrame(frame);
    });
  const scene = (name) => document.querySelector(`.scene[data-scene="${name}"]`);
  // To a place in a scene: 0 is where it has just arrived, 1 is its end.
  function glide(name, p, secs, { ease = smooth, each, till } = {}) {
    const el = scene(name) || $(name).closest(".band");
    const from = scrollY;
    return over(secs, (k) => {
      const r = el.getBoundingClientRect();
      const into = scene(name) ? Math.max(r.height - innerHeight, 0) * p : -innerHeight * 0.18;
      const to = scrollY + r.top + into;
      scrollTo(0, calm.matches ? to : from + (to - from) * ease(k));
      const { scene: here } = document.body.dataset;
      tune?.scene(SOUND[here] ?? here);
      each?.(k);
    }, till);
  }
  function put(x, y) {
    at.x = x;
    at.y = y;
    hand.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`;
    // The mascots look at this pointer as they do at yours.
    dispatchEvent(new PointerEvent("pointermove", { clientX: x, clientY: y, pointerType: "mouse" }));
  }
  function point(el, secs = 0.65) {
    const { x, y } = at;
    return over(secs, (k) => {
      const r = el.getBoundingClientRect();
      const [tx, ty] = [r.left + r.width * 0.55, r.top + r.height * 0.6];
      const e = calm.matches ? 1 : smooth(k);
      const bend = calm.matches ? 0 : Math.sin(Math.PI * k) * Math.min(Math.hypot(tx - x, ty - y) * 0.12, 60);
      put(x + (tx - x) * e, y + (ty - y) * e - bend);
    });
  }
  async function press(el, sound = "click", note) {
    hand.classList.add("down");
    if (!calm.matches) el.animate([{ scale: 1 }, { scale: 0.95 }, { scale: 1 }], { duration: 220, easing: "ease-out" });
    await over(0.09);
    el.click();
    tune?.[sound](note);
    hand.classList.remove("down");
  }
  // Waits for a moment of the music, or for a while without music.
  const wait = (till, secs) => over(secs, undefined, till);
  const go = async (el, sound, note, secs) => {
    await point(el, secs);
    await press(el, sound, note);
  };
  // Calls back once for every mark that is passed.
  const marks = (list, fn) => {
    let n = 0;
    return (k) => {
      while (n < list.length && k >= list[n]) fn(n++);
    };
  };

  const PLAY = [
    async function hello() {
      await over(0.9);
      await go($("pet"), "boop", 0, 0.9);
      await over(0.8);
      const hill = scene("start").querySelector(".hill");
      if (hill.offsetParent) await go(hill, "boop", 4, 0.8);
      await over(0.9);
    },
    async function plays() {
      await glide("plays", 0.03, 1.7);
      await over(1.1);
      const next = Array.from({ length: 9 }, (_, i) => ((i + 1) / 10 - 0.03) / 0.94);
      await glide("plays", 0.97, 15, { ease: even, each: marks(next, (n) => tune?.boop([4, 0, 7, 4, 9, 7, 0, 4, 12][n])) });
      tune?.cheer();
      await over(1.6);
    },
    async function focus() {
      // The clock stands still until it is really there, and then runs in one go.
      await glide("focus", 0, 1.7);
      await over(0.7);
      tune?.tick(true);
      const done = marks([0.95], () => {
        tune?.tick(false);
        tune?.cheer();
      });
      await glide("focus", 0.76, 3.8, { ease: even, each: done });
      await over(1.5);
    },
    async function water() {
      await glide("water", 0.5, 1.7);
      await point($("drink"), 0.6);
      // Until the day's two litres are in.
      for (let i = 0; i < 8; i++) {
        await press($("drink"), "drop", i * 2);
        if (/^2\D/.test($("litres").textContent)) break;
        await over(0.34);
      }
      tune?.cheer();
      await over(1.5);
    },
    async function shelf() {
      await glide("shelf", 0.04, 1.7);
      await over(0.3);
      // Every one of them, faster and faster.
      const files = [...$("files").children];
      for (const [i, file] of files.entries()) await go(file, "toss", [0, 2, 4, 7, 9][i % 5], 0.55 - 0.07 * i);
      await over(1.1);
      // And down they come again.
      await go($("back"), "drop", 7, 0.8);
      await over(1.5);
    },
    async function music() {
      // It arrives on the first beat, where the song starts from the top. Every
      // line lasts two beats, and the pause falls right after the fourth line.
      const top = tune?.next(1.3);
      tune?.restart(top);
      await glide("music", 0, 1.7, { till: top });
      if ($("play").textContent !== all.pause) $("play").click();
      const two = 2 * Brimsy.Tune.BEAT;
      const rest = top && top + 4 * two;
      tune?.halt(rest);
      await glide("music", 0.7, 3.5 * two, { ease: even, till: top && top + 3.5 * two });
      await point($("play"), 0.35);
      await wait(rest && rest - 0.09, 0.1);
      await press($("play"));
      tune?.hold(true);
      await over(0.9);
      await press($("play"));
      tune?.hold(false);
      // The last line comes one beat later.
      await glide("music", 0.98, 1.4 * two, { ease: even });
      await over(0.7);
    },
    async function code() {
      await glide("code", 0.02, 1.7);
      let typed = 0;
      await glide("code", 0.98, 5, {
        ease: even,
        each(k) {
          const act = Math.floor(k * 25);
          if (act !== typed) tune?.key();
          typed = act;
        },
      });
      await over(0.5);
    },
    async function team() {
      await glide("team", 0.02, 1.7);
      await glide("team", 0.78, 3.4, { ease: even, each: marks([0.22, 0.45, 0.7], (n) => tune?.boop(n * 4)) });
      tune?.worry();
      await over(0.6);
      await go($("answer"), "cheer");
      await over(1.3);
    },
    async function battery() {
      await glide("battery", 0, 1.7);
      if ($("plug").textContent === all.unplug) $("plug").click();
      // The music runs down with it.
      await glide("battery", 0.74, 3.2, { ease: even, each: (k) => tune?.open(1 - 0.85 * k) });
      tune?.worry();
      await over(0.7);
      await go($("plug"), "charge");
      // And it is back at once, fuller than before.
      await wait(tune?.next(0.25, 4), 0.25);
      tune?.back();
      await over(2.3);
    },
    async function taskbar() {
      await glide("taskbar", 0, 1.7);
      await over(0.9);
      const off = Array.from({ length: 7 }, (_, i) => 0.3 + 0.05 * i);
      await glide("taskbar", 0.2, 2.6, { ease: even, each: marks(off, (n) => tune?.toss([0, 2, 4, 7, 9, 12, 14][n])) });
      await over(0.7);
      const [, sound, , month, bell] = $("taskbar").querySelectorAll("button.fly");
      await go(sound, "click", undefined, 0.9);
      await over(0.9);
      await go(month, "click", undefined, 0.5);
      await over(0.9);
      await go(bell, "click", undefined, 0.45);
      await over(0.8);
      const moon = $("taskbar").querySelector('[data-flip="moon"]');
      await go(moon, "boop", 0, 0.6);
      await over(1.3);
      await press(moon, "boop", 4);
      await over(0.7);
    },
    async function aside() {
      await glide("aside", 0.5, 1.7);
      await over(0.3);
      await go($("aside"), "click");
      await over(0.35);
      await go($("tabs").children[2], "cheer", undefined, 0.8);
      await over(3.3);
    },
    async function yours() {
      await glide("yours", 0.5, 1.7);
      const tints = $("tints").children;
      const picks = $("picks").children;
      await go(tints[4], "boop", 0);
      await over(0.3);
      await go(picks[6], "boop", 4);
      await over(0.4);
      await go(tints[6], "boop", 7);
      await over(0.3);
      await go(picks[9], "boop", 12);
      await over(0.3);
      const size = $("size");
      await point(size, 0.5);
      const was = +size.value;
      await over(1.7, (k) => {
        const next = String(Math.round((was + 38 * Math.sin(2 * Math.PI * k)) / 5) * 5);
        if (next === size.value) return;
        size.value = next;
        size.dispatchEvent(new Event("input", { bubbles: true }));
      });
      await over(0.5);
    },
    async function info() {
      await glide("light", 0, 2);
      await over(2.4);
      await glide("more", 0, 1.8);
      await over(1.6);
    },
    async function end() {
      await glide("end", 0.6, 3.2);
      await over(1.2);
      await go($("pet"), "boop", 4, 0.8);
      await over(0.8);
      tune?.last();
      await over(4.6);
    },
  ];

  async function show() {
    stop();
    ended = false;
    const mine = (run = {});
    try {
      tune = new Brimsy.Tune();
      tune.c.resume();
      tune.volume(level());
    } catch {
      tune = null; // no sound on this device: the rest goes on
    }
    scrollTo(0, 0);
    bar.classList.remove("ended");
    bar.hidden = hand.hidden = false;
    stopper.textContent = words.stop;
    line.style.transform = "scaleX(0)";
    stopper.focus({ preventScroll: true });
    const r = start.getBoundingClientRect();
    put(r.left + r.width / 2, r.top + r.height / 2);
    try {
      for (let i = 0; i < PLAY.length; i++) {
        await PLAY[i]();
        line.style.transform = `scaleX(${(i + 1) / PLAY.length})`;
      }
    } catch (e) {
      if (run === mine) stop();
      if (e !== STOP) throw e;
      return;
    }
    stop();
    // It stays for a moment to be played again.
    ended = true;
    bar.hidden = false;
    bar.classList.add("ended");
    stopper.textContent = words.again;
  }
  function stop() {
    if (run) document.documentElement.dispatchEvent(new PointerEvent("pointerleave"));
    run = null;
    tune?.stop();
    tune = null;
    if (bar.contains(document.activeElement)) document.activeElement.blur();
    hand.classList.remove("down");
    bar.hidden = hand.hidden = true;
    ended = false;
  }

  const level = () => (quiet ? 0 : volume.value / 100);
  function sound() {
    tune?.volume(level());
    sounder.setAttribute("aria-label", quiet ? words.sound : words.mute);
    sounder.title = quiet ? words.sound : words.mute;
    bar.classList.toggle("quiet", quiet);
  }
  sounder.addEventListener("click", () => {
    quiet = !quiet;
    if (!quiet && volume.value === "0") volume.value = 50;
    sound();
  });
  volume.addEventListener("input", () => {
    quiet = volume.value === "0";
    sound();
  });
  sound();
  start.addEventListener("click", show);
  stopper.addEventListener("click", () => (ended ? show() : stop()));

  // The visitor takes over.
  const mine = (e) => e.isTrusted && (run || ended) && !bar.contains(e.target);
  for (const type of ["wheel", "touchstart", "pointerdown"]) {
    addEventListener(type, (e) => mine(e) && stop(), { passive: true, capture: true });
  }
  addEventListener("keydown", (e) => {
    if (!e.isTrusted || !(run || ended)) return;
    // Only keys that move the page or press something: the volume keys and a
    // screenshot leave it running.
    const taking = [" ", "Enter", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"].includes(e.key);
    if (e.key === "Escape" || (taking && !bar.contains(e.target))) stop();
  }, true);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) tune?.c.suspend();
    else tune?.c.resume();
  });
  start.closest(".try").hidden = false;
})();
