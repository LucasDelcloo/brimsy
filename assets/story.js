// What happens in the notch follows from where you are on the page, never from
// how you got there: scroll fast, back or halfway, and it goes on from there.
(() => {
  "use strict";
  const $ = (id) => document.getElementById(id);
  const words = JSON.parse($("words").textContent);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const night = matchMedia("(prefers-color-scheme: dark)");
  const { Stage, World, Spring, Taskbar, TINT, HIGH } = Brimsy;
  const stage = new Stage($("stage"), { still: calm.matches });
  const world = new World($("world"), $("sky"), calm.matches);
  const edge = () => {
    stage.edge = night.matches ? "rgba(255,255,255,.16)" : "transparent";
    world.dark = night.matches;
    stage.dirty = world.dirty = true;
  };
  night.addEventListener("change", edge);
  edge();

  const pet = $("pet");
  const files = [...$("files").children].map((el) => ({
    el, w: 0, h: 0, mine: null, kept: false, home: true, held: false,
    at: [new Spring(innerWidth / 2, 120, 17), new Spring(0, 120, 17), new Spring(0, 90, 13), new Spring(0.12, 150, 21)],
  }));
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
  const UP = 0.05; // from here on, the taskbar moves into the notch
  const OPEN = 0.16; // and here its first panel has its turn

  let playing = true;
  let answered = false;
  let glasses = 2;
  let was = {};
  let shown = "";
  const awake = {};
  let plugged = false;
  let charge = 100;
  let asideUntil = 0;
  let shift = false;
  let tab = 0;
  let found = false;
  const mine = { kind: "bolitas", tint: null, size: 120 };

  const put = (el, text) => {
    if (el.textContent !== text) el.textContent = text;
  };
  const middle = (el) => {
    const b = el.getBoundingClientRect();
    return { x: b.left + b.width / 2, y: b.top + b.height / 2 };
  };
  // Where the notch ends.
  const chin = () => ({ x: innerWidth / 2, y: pet.offsetHeight });

  // A list whose lines light up as you scroll. Click one and it stays there
  // until you scroll on.
  class Lines {
    // With `steady`, a pick stays until the scrolling gets there itself, so
    // that it does not run past all the others first.
    constructor(box, steady = false) {
      this.steady = steady;
      this.items = [...box.querySelectorAll("button")];
      this.picked = null;
      box.addEventListener("click", (e) => {
        const at = this.items.indexOf(e.target.closest("button"));
        if (at >= 0) this.pick(at);
      });
    }
    pick(at) {
      this.picked = at;
      this.from = scrollY;
      update();
    }
    at(p) {
      const own = Math.min(Math.floor(p * this.items.length), this.items.length - 1);
      const moved = scrollY - this.from;
      const towards = this.steady && moved * (this.picked - own) > 0;
      if (this.picked !== null && Math.abs(moved) > 40 && !towards) this.picked = null;
      const at = this.picked ?? own;
      this.items.forEach((b, i) => b.setAttribute("aria-pressed", String(i === at)));
      return at;
    }
  }
  const acts = new Lines($("acts"));
  const lyrics = new Lines($("lyrics"));
  const turns = new Lines($("turns"));
  // With the keyboard, the one you reach comes to the middle.
  $("turns").addEventListener("focusin", (e) => {
    if (e.target.matches(":focus-visible")) turns.pick(turns.items.indexOf(e.target));
  });
  const bars = new Lines($("panels"), true);
  const taskbar = new Taskbar($("taskbar"), words.bar, bars.items.map((b) => b.textContent), calm.matches, (i) => bars.pick(i));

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
    // Ten things that happen, and who acts them out.
    plays(p) {
      const at = turns.at(p), { kind, moment, tone } = turns.items[at].dataset;
      $("turns").style.setProperty("--at", at);
      document.body.style.setProperty("--tone", tone);
      world.show("plays", { at });
      return { ...one(`act-${kind}`, kind, null, moment), high: HIGH };
    },
    focus(p) {
      const left = Math.max(0, Math.round(1500 * (1 - p / 0.72)));
      const two = (n) => String(n).padStart(2, "0");
      put($("clock"), `${two(Math.floor(left / 60))}:${two(left % 60)}`);
      put($("clock-note"), left === 0 ? words.done : left === 1500 ? words.scroll : words.focus);
      world.show("focus", { ...middle($("clock")), left: left / 1500 });
      return { ...one("bolitas", "bolitas", null, left ? "focus" : "idle"), done: left === 0 };
    },
    water() {
      world.show("water", { level: glasses / 8 });
      return one("michi", "michi", null, "idle");
    },
    // The files go up one by one as you scroll. One you threw or took back
    // yourself stays where you put it until you leave.
    shelf(p) {
      const n = files.length;
      files.forEach((f, i) => (f.kept = f.mine ?? p > 0.22 + (0.6 * (i + 0.5)) / n));
      const kept = files.filter((f) => f.kept).length;
      $("back").disabled = kept === 0;
      const busy = files.some((f) => f.held || (f.kept && !f.home));
      const landed = files.filter((f) => f.kept && f.home).length;
      return { cast: [{ id: "kero", kind: "kero", tint: null, moment: busy ? "catch" : "idle" }], more: landed };
    },
    music(p) {
      const at = lyrics.at(p);
      const far = lyrics.picked === null ? p : (at + 0.1) / lyrics.items.length;
      $("song").style.transform = `scaleX(${far.toFixed(4)})`;
      world.show("music", { playing });
      return one("boo", "boo", null, playing ? "music" : "idle");
    },
    code(p) {
      const { act } = acts.items[acts.at(p)].dataset;
      world.show("code", { act });
      return one("claude", "pixel", "orange", act);
    },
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
        if (h) put(li.lastElementChild, words[h.moment]);
      }
      $("answer").disabled = !on.some((h) => h.moment === "wait");
      world.show("team", { lanes: on.map((h) => ({ waits: h.moment === "wait" })) });
      const cast = on.slice(0, innerWidth <= 760 ? 2 : 3);
      return { cast, more: on.length - cast.length };
    },
    // It runs down as you scroll. On the charger it fills up by itself.
    battery(p) {
      if (plugged && p < 0.5) plug(false);
      const left = Math.round(100 - 92 * Math.min(p / 0.72, 1));
      if (!plugged) charge = left;
      put($("percent"), `${Math.round(charge)} %`);
      world.show("battery", { level: charge / 100, charging: plugged });
      const low = !plugged && charge <= 15;
      return one("bolitas", "bolitas", null, low ? "worried" : "idle");
    },
    // First the bar, then its icons in the notch, then one panel after the other.
    taskbar(p) {
      const up = Math.min(Math.max(Math.ceil((p - UP) / 0.011), 0), 7);
      const at = bars.at(Math.max(p - OPEN, 0) / (1 - OPEN));
      taskbar.show(true, bars.picked === null ? up : 7, at);
      world.show("taskbar", { free: taskbar.open });
      aside();
      return one("ollie", "ollie", null, "idle");
    },
    aside() {
      world.show("aside", { tab });
      return one("pinchy", "pinchy", null, "idle");
    },
    yours() {
      world.show("yours", { color: TINT[mine.tint] ?? "#b9b2c6" });
      return one(`my-${mine.kind}`, mine.kind, mine.tint, "idle");
    },
    end() {
      const kinds = innerWidth <= 760 ? ["bolitas", "michi"] : ["michi", "bolitas", "boo"];
      const moment = (k) => (awake[k] > seconds() ? "idle" : "asleep");
      return { cast: kinds.map((k) => ({ id: k, kind: k, tint: null, moment: moment(k) })), more: 0 };
    },
  };

  function update() {
    const [name, p] = place();
    if (name !== was.name) enter(name);
    const { cast, more, high, done = false } = PLAY[name](p);
    if (world.scene !== name) world.show(name);
    const small = name === "info";
    const key = `${small} ${more} ${cast.map((c) => c.id + c.moment + c.tint)}`;
    stage.tall(high);
    stage.zoomTo(name === "yours" ? mine.size / 160 : 1);
    if (key !== shown) {
      shown = key;
      stage.small = small;
      stage.cast(cast, more);
    }
    // Proud when the time runs out in front of you, not when you jump past it.
    if (done && was.name === "focus" && !was.done) {
      stage.burst("bolitas", "proud");
      world.cheer(chin().x, chin().y);
    }
    was = { name, done };
  }

  // Another scene: who was peeking goes down, and what you had set aside ends.
  function enter(name) {
    document.body.dataset.scene = name;
    $("tabs").inert = name !== "aside";
    if (name !== "taskbar") {
      bars.picked = null;
      taskbar.show(false, 0, taskbar.at);
    }
    asideUntil = 0;
    aside();
    for (const f of files) f.mine = null;
    fly();
    for (const h of hills) h.up(h.scene === name);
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
  // The helpers go on with their work, and who was woken nods off again.
  setInterval(() => {
    if (!document.hidden && (was.name === "team" || was.name === "end")) update();
  }, 200);
  calm.addEventListener("change", () => {
    for (const s of [stage, world, taskbar, ...hills.map((h) => h.stage), ...picks.map((k) => k.stage)]) {
      s.still = calm.matches;
      s.dirty = true;
    }
    soon();
  });

  const litres = new Intl.NumberFormat(document.documentElement.lang, { minimumFractionDigits: 2 });
  function water() {
    $("litres").textContent = litres.format(glasses * 0.25);
  }
  $("drink").addEventListener("click", () => {
    glasses = glasses < 8 ? glasses + 1 : 1;
    water();
    update();
    stage.burst("michi", glasses === 8 ? "proud" : "sip");
    const { x, y } = chin();
    if (glasses === 8) world.cheer(x, y);
    world.drip(x, y);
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
    world.cheer(chin().x, chin().y, 20);
  });

  // ---------- the files ----------
  const REST = [[0.02, 0.04, -7], [0.38, 0, 5], [0.72, 0.1, -3], [0.16, 0.86, 6], [0.58, 0.88, -8]];
  let flying = false;
  let flewAt = 0;
  // Where a file is meant to be: on the desk, in the notch or at the pointer.
  function goal(f, i) {
    if (f.held) return [f.hand.x, f.hand.y, f.swing, 1.06];
    const hidden = was.name !== "shelf" && document.body.dataset.scene !== "shelf";
    if (f.kept || hidden) {
      const { x, y } = chin();
      return [x, y * 0.45, 0, 0.12];
    }
    const d = $("desk").getBoundingClientRect(), [x, y, turn] = REST[i];
    return [d.left + x * (d.width - f.w) + f.w / 2, d.top + y * (d.height - f.h) + f.h / 2, turn, 1];
  }
  function flight(ms) {
    const dt = Math.min((ms - flewAt) / 1000, 0.033);
    flewAt = ms;
    let moving = false;
    let landed = false;
    files.forEach((f, i) => {
      const to = goal(f, i);
      f.at.forEach((s, k) => {
        s.to = to[k];
        if (calm.matches) [s.v, s.speed] = [s.to, 0];
        else s.step(dt);
      });
      const [x, y, turn, size] = f.at.map((s) => s.v);
      const home = to[3] < 0.5 && size < 0.3;
      if (home !== f.home) {
        f.home = home;
        landed = true;
        if (home && f.kept && was.name === "shelf") f.gulp = true;
      }
      f.el.style.visibility = home ? "hidden" : "visible";
      f.el.style.transform = `translate(${x - f.w / 2}px, ${y - f.h / 2}px) rotate(${turn}deg) scale(${Math.max(size, 0)})`;
      f.el.style.opacity = Math.min(Math.max((size - 0.12) * 5, 0), 1);
      moving ||= f.held || f.at.some((s, k) => Math.abs(s.to - s.v) > (k === 3 ? 0.002 : 0.2) || Math.abs(s.speed) > (k === 3 ? 0.01 : 1));
    });
    if (landed) {
      update();
      if (files.some((f) => f.gulp)) stage.burst("kero", "gulp");
      for (const f of files) f.gulp = false;
    }
    flying = moving;
    if (moving) requestAnimationFrame(flight);
  }
  function fly() {
    if (flying) return;
    flying = true;
    flewAt = performance.now();
    requestAnimationFrame(flight);
  }
  function measure() {
    for (const f of files) [f.w, f.h] = [f.el.offsetWidth, f.el.offsetHeight];
    fly();
  }
  files.forEach((f) => {
    const { el } = f;
    el.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      el.setPointerCapture(e.pointerId);
      f.grip = { x: f.at[0].v - e.clientX, y: f.at[1].v - e.clientY };
      f.from = { x: e.clientX, y: e.clientY };
      f.hand = { x: f.at[0].v, y: f.at[1].v };
      f.last = { y: e.clientY, t: e.timeStamp, v: 0 };
      f.swing = 0;
      f.held = true;
      el.style.zIndex = 1;
      update();
      fly();
    });
    el.addEventListener("pointermove", (e) => {
      if (!f.held) return;
      const before = f.hand.x;
      f.hand = { x: e.clientX + f.grip.x, y: e.clientY + f.grip.y };
      f.swing = Math.min(Math.max((f.hand.x - before) * 1.4, -16), 16);
      const dt = Math.max(e.timeStamp - f.last.t, 1);
      f.last = { y: e.clientY, t: e.timeStamp, v: 0.6 * ((e.clientY - f.last.y) / dt) + 0.4 * f.last.v };
    });
    const drop = (e) => {
      if (!f.held) return;
      f.held = false;
      el.style.zIndex = "";
      const still = Math.hypot(e.clientX - f.from.x, e.clientY - f.from.y) < 6;
      // Tapped, thrown up, or let go on the notch.
      const thrown = f.last.v < -0.7 && e.timeStamp - f.last.t < 90;
      f.mine = e.type === "pointerup" && (still || thrown || e.clientY < chin().y + 40);
      update();
      fly();
    };
    el.addEventListener("pointerup", drop);
    el.addEventListener("pointercancel", drop);
    el.addEventListener("click", (e) => {
      if (e.detail) return; // the pointer did it already
      f.mine = true;
      update();
      fly();
    });
  });
  $("back").addEventListener("click", () => {
    for (const f of files) f.mine = false;
    update();
    fly();
  });

  // ---------- the battery ----------
  function plug(on) {
    plugged = on;
    put($("plug"), on ? words.unplug : words.plug);
    if (on) charging(performance.now());
  }
  let chargedAt = 0;
  function charging(ms) {
    if (!plugged) return;
    const dt = Math.min(ms - chargedAt, 50) / 1000;
    chargedAt = ms;
    charge = Math.min(charge + dt * 34, 100);
    if (was.name === "battery") update();
    if (charge < 100) requestAnimationFrame(charging);
  }
  $("plug").addEventListener("click", () => {
    const low = charge <= 15;
    plug(!plugged);
    update();
    if (plugged) stage.burst("bolitas", low ? "relieved" : "gulp");
  });

  // ---------- out of the way ----------
  function aside() {
    // With the taskbar in it, the notch is the open one of taskbar.js.
    const on = shift || performance.now() < asideUntil || taskbar.open;
    stage.aside(on);
    pet.hidden = on;
    if (!on && found && was.name === "aside") stage.burst("pinchy", "proud");
    if (!on) found = false;
  }
  for (const type of ["keydown", "keyup"]) {
    addEventListener(type, (e) => {
      if (e.key !== "Shift" || shift === (type === "keydown")) return;
      shift = !shift;
      aside();
    });
  }
  addEventListener("blur", () => {
    shift = false;
    aside();
  });
  $("aside").addEventListener("click", () => {
    asideUntil = performance.now() + 4000;
    aside();
    setTimeout(aside, 4050);
  });
  const tabs = [...$("tabs").children];
  const story = $("aside-note").textContent;
  tabs.forEach((b, i) => {
    b.setAttribute("aria-pressed", String(i === 0));
    b.addEventListener("click", () => {
      tab = i;
      tabs.forEach((x, j) => x.setAttribute("aria-pressed", String(j === i)));
      put($("aside-note"), i === 2 ? words.found : story);
      if (i === 2) {
        found = true;
        const { x, y } = middle(b);
        world.cheer(x, y + 20);
      }
      update();
    });
  });

  // ---------- dress it up ----------
  const picks = [...$("picks").children].map((el) => {
    const { kind } = el.dataset;
    const own = new Stage(el.firstElementChild, { still: calm.matches, shape: "pill", wide: 72 });
    const wear = () => own.cast([{ id: kind, kind, tint: mine.tint, moment: "idle" }]);
    wear();
    el.addEventListener("click", () => {
      mine.kind = kind;
      for (const k of picks) k.el.setAttribute("aria-pressed", String(k.el === el));
      own.burst(kind, "gulp");
      update();
    });
    return { el, kind, stage: own, wear };
  });
  $("tints").addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    mine.tint = b.dataset.tint || null;
    for (const x of $("tints").children) x.setAttribute("aria-pressed", String(x === b));
    document.body.style.setProperty("--pick", TINT[mine.tint] ?? "#cfc9d8");
    for (const k of picks) k.wear();
    update();
    stage.burst(`my-${mine.kind}`, "gulp");
  });
  for (const b of $("tints").children) b.style.setProperty("--c", TINT[b.dataset.tint] ?? "conic-gradient(#f5f5f5 0 34%, #ffc857 0 67%, #64d2ff 0)");
  $("size").addEventListener("input", (e) => {
    mine.size = +e.target.value;
    $("size-now").textContent = `${mine.size} %`;
    update();
  });

  // ---------- who peeks over the bottom edge ----------
  const hills = [...document.querySelectorAll(".hill")].map((el) => {
    let { kind } = el.dataset;
    const own = new Stage(el.firstElementChild, { still: calm.matches, shape: "hill", wide: 86 });
    const { scene } = el.closest(".scene").dataset;
    const rest = scene === "end" ? "asleep" : "idle";
    const be = (moment) => own.cast([{ id: kind, kind, tint: kind === "pixel" ? "orange" : null, moment }]);
    be(rest);
    let nap;
    el.addEventListener("pointerenter", () => own.burst(kind, "gulp"));
    el.addEventListener("click", () => {
      own.pet(null);
      if (rest !== "asleep") return;
      clearTimeout(nap);
      be("idle");
      nap = setTimeout(() => be(rest), AWAKE_S * 1000);
    });
    let later;
    return {
      stage: own,
      scene,
      up(on) {
        clearTimeout(later);
        if (!on) return el.classList.remove("up");
        later = setTimeout(() => el.classList.add("up"), 120 + 110 * [...el.parentElement.children].indexOf(el));
      },
      get kind() { return kind; },
      // Down for a moment, and up comes somebody else.
      duck(next) {
        el.classList.remove("up");
        clearTimeout(later);
        later = setTimeout(() => {
          kind = next;
          own.actors = [];
          be(rest);
          later = setTimeout(() => el.classList.add("up"), 380);
        }, 420);
      },
    };
  });
  setInterval(() => {
    if (document.hidden || calm.matches || was.name !== "start") return;
    const here = hills.filter((h) => h.scene === "start");
    const any = (list) => list[Math.floor(Math.random() * list.length)];
    // Everybody gets a turn, and nobody is there twice.
    const free = picks.map((k) => k.kind).filter((k) => k !== "bolitas" && !here.some((h) => h.kind === k));
    any(here).duck(any(free));
  }, 3400);

  // ---------- the list of what else there is ----------
  // Those of the first list, in its order; the list of Rusty Files has none.
  const HINTS = ["music", "music", "gulp", "read", "proud", "write", "sip", "relieved", "wait", "gulp", "aside", "proud", "music"];
  document.querySelectorAll(".index > div").forEach((el, i) => {
    if (!HINTS[i]) return;
    el.addEventListener("pointerenter", (e) => {
      if (e.pointerType !== "mouse" || was.name !== "info") return;
      if (HINTS[i] !== "aside") return stage.burst("bolitas", HINTS[i], 1.8);
      asideUntil = performance.now() + 900;
      aside();
      setTimeout(aside, 950);
    });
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
    world.move(e.clientX, e.clientY);
    if (e.pointerType !== "mouse") return;
    for (const s of [stage, ...hills.map((h) => h.stage), ...picks.map((k) => k.stage)]) if (s.seen) s.lookAt(e.clientX, e.clientY);
  }, { passive: true });
  addEventListener("pointerup", (e) => {
    if (e.pointerType !== "mouse") world.mouse = null;
  });
  document.documentElement.addEventListener("pointerleave", () => (world.mouse = null));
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
  addEventListener("scroll", () => was.name === "shelf" && fly(), { passive: true });
  addEventListener("resize", measure);
  measure();
  hold();
})();
