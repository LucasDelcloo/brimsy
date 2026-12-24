// What happens in the notch follows from where you are on the page, never from
// how you got there: scroll fast, back or halfway, and it goes on from there.
(() => {
  "use strict";
  const $ = (id) => document.getElementById(id);
  const words = JSON.parse($("words").textContent);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const night = matchMedia("(prefers-color-scheme: dark)");
  const stage = new Brimling.Stage($("stage"), { still: calm.matches });
  const edge = () => {
    stage.edge = night.matches ? "rgba(255,255,255,.16)" : "transparent";
    stage.dirty = true;
  };
  night.addEventListener("change", edge);
  edge();

  const scenes = [...document.querySelectorAll(".scene")];
  const seconds = () => performance.now() / 1000;
  const HELPERS = [
    { id: "claude", tint: "orange", at: 0 },
    { id: "codex", tint: "white", at: 0.18 },
    { id: "gravity", tint: "blue", at: 0.36 },
    { id: "copilot", tint: "purple", at: 0.54 },
  ];
  const ASKS = 0.7; // from here on, Codex needs you
  const STEPS = ["think", "read", "web", "write", "run"];
  const AWAKE_S = 6;

  let playing = true;
  let answered = false;
  let glasses = 2;
  let was = {};
  let shown = "";
  const awake = {};

  // A list whose lines light up as you scroll. Click one and it stays there
  // until you scroll on.
  class Lines {
    constructor(box) {
      this.items = [...box.querySelectorAll("button")];
      this.picked = null;
      box.addEventListener("click", (e) => {
        const at = this.items.indexOf(e.target.closest("button"));
        if (at < 0) return;
        this.picked = at;
        this.from = scrollY;
        update();
      });
    }
    at(p) {
      if (this.picked !== null && Math.abs(scrollY - this.from) > 40) this.picked = null;
      const at = this.picked ?? Math.min(Math.floor(p * this.items.length), this.items.length - 1);
      this.items.forEach((b, i) => b.setAttribute("aria-pressed", String(i === at)));
      return at;
    }
  }
  const acts = new Lines($("acts"));
  const lyrics = new Lines($("lyrics"));

  // The scene in the middle of the window, and how far through it you are.
  function place() {
    const mid = innerHeight / 2;
    let scene = scenes[0];
    for (const s of scenes) if (s.getBoundingClientRect().top <= mid) scene = s;
    const r = scene.getBoundingClientRect();
    const way = r.height - innerHeight;
    return [scene.dataset.scene, way > 0 ? Math.min(Math.max(-r.top / way, 0), 1) : 0];
  }

  const one = (id, kind, tint, moment) => ({ cast: [{ id, kind, tint, moment }], more: 0 });
  const PLAY = {
    start: () => one("bolitas", "bolitas", null, "idle"),
    info: () => one("bolitas", "bolitas", null, "idle"),
    focus(p) {
      const left = Math.max(0, Math.round(1500 * (1 - p / 0.72)));
      const two = (n) => String(n).padStart(2, "0");
      $("clock").textContent = `${two(Math.floor(left / 60))}:${two(left % 60)}`;
      $("clock-note").textContent = left === 0 ? words.done : left === 1500 ? words.scroll : words.focus;
      return { ...one("bolitas", "bolitas", null, left ? "focus" : "idle"), done: left === 0 };
    },
    water: () => one("michi", "michi", null, "idle"),
    music(p) {
      const at = lyrics.at(p);
      const far = lyrics.picked === null ? p : (at + 0.1) / lyrics.items.length;
      $("song").style.transform = `scaleX(${far.toFixed(4)})`;
      return one("boo", "boo", null, playing ? "music" : "idle");
    },
    code: (p) => one("claude", "pixel", "orange", acts.items[acts.at(p)].dataset.act),
    team(p) {
      if (p < ASKS) answered = false;
      const beat = calm.matches ? 0 : seconds();
      const on = HELPERS.filter((h) => p >= h.at).map((h, i) => {
        const asks = h.id === "codex" && p >= ASKS && !answered;
        const step = STEPS[(Math.floor(beat / (2.3 + 0.4 * i)) + 2 * i) % STEPS.length];
        return { id: h.id, kind: "pixel", tint: h.tint, moment: asks ? "wait" : step };
      });
      for (const li of $("team").children) {
        const h = on.find((x) => x.id === li.dataset.id);
        li.classList.toggle("on", !!h);
        if (h) li.lastElementChild.textContent = words[h.moment];
      }
      $("answer").disabled = !on.some((h) => h.moment === "wait");
      const cast = on.slice(0, innerWidth <= 760 ? 2 : 3);
      return { cast, more: on.length - cast.length };
    },
    end() {
      const kinds = innerWidth <= 760 ? ["bolitas", "michi"] : ["michi", "bolitas", "boo"];
      const moment = (k) => (awake[k] > seconds() ? "idle" : "asleep");
      return { cast: kinds.map((k) => ({ id: k, kind: k, tint: null, moment: moment(k) })), more: 0 };
    },
  };

  function update() {
    const [name, p] = place();
    const { cast, more, done = false } = PLAY[name](p);
    document.body.dataset.scene = name;
    const small = name === "info";
    const key = `${small} ${more} ${cast.map((c) => c.id + c.moment)}`;
    if (key !== shown) {
      shown = key;
      stage.small = small;
      stage.cast(cast, more);
    }
    // Proud when the time runs out in front of you, not when you jump past it.
    if (done && was.name === "focus" && !was.done) stage.burst("bolitas", "proud");
    was = { name, done };
  }

  let waiting = false;
  const soon = () => {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(() => {
      waiting = false;
      update();
    });
  };
  // A scene that is taller than the window is held still by its lower end.
  const inners = document.querySelectorAll(".inner");
  const hold = () => {
    const tops = [...inners].map((s) => Math.min(0, innerHeight - s.offsetHeight));
    inners.forEach((s, i) => (s.style.top = `${tops[i]}px`));
    soon();
  };
  addEventListener("scroll", soon, { passive: true });
  addEventListener("resize", hold);
  hold();
  // The helpers go on with their work, and who was woken nods off again.
  setInterval(() => {
    if (!document.hidden && (was.name === "team" || was.name === "end")) update();
  }, 200);
  calm.addEventListener("change", () => {
    stage.still = calm.matches;
    stage.dirty = true;
    soon();
  });

  const litres = new Intl.NumberFormat(document.documentElement.lang, { minimumFractionDigits: 2 });
  function water() {
    $("litres").textContent = litres.format(glasses * 0.25);
    $("level").style.transform = `translateY(${76 - glasses * 9}%)`;
  }
  $("drink").addEventListener("click", () => {
    glasses = glasses < 8 ? glasses + 1 : 1;
    water();
    stage.burst("michi", glasses === 8 ? "proud" : "sip");
  });
  water();

  $("play").addEventListener("click", () => {
    playing = !playing;
    $("play").textContent = playing ? words.pause : words.play;
    update();
  });

  $("answer").addEventListener("click", () => {
    answered = true;
    update();
    stage.burst("codex", "proud");
  });

  const wake = (id) => {
    awake[id] = seconds() + AWAKE_S;
  };
  for (const kind of ["pointerenter", "focusin"]) {
    $("get").addEventListener(kind, () => {
      ["michi", "bolitas", "boo"].forEach(wake);
      update();
    });
  }

  addEventListener("pointermove", (e) => {
    if (e.pointerType === "mouse") stage.lookAt(e.clientX, e.clientY);
  }, { passive: true });
  const pet = $("pet");
  pet.addEventListener("click", (e) => {
    const id = stage.pet(e.detail ? e.clientX : null);
    if (id && was.name === "end") {
      wake(id);
      update();
    }
  });
  let size = "";
  stage.onresize = (w, h) => {
    const next = `${Math.round(w)}px ${Math.round(h)}px`;
    if (next === size) return;
    size = next;
    [pet.style.width, pet.style.height] = next.split(" ");
  };
  update();
})();
