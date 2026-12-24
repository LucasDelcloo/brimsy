// What happens in the notch follows from where you are on the page, never from
// how you got there: scroll fast, back or halfway, and it goes on from there.
(() => {
  "use strict";
  const $ = (id) => document.getElementById(id);
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const stage = new Brimling.Stage($("stage"), { still: calm.matches });
  const night = matchMedia("(prefers-color-scheme: dark)");
  const edge = () => { stage.edge = night.matches ? "rgba(255,255,255,.16)" : "transparent"; stage.dirty = true; };
  night.addEventListener("change", edge);
  edge();

  const scenes = [...document.querySelectorAll(".scene")];
  const acts = [...$("acts").children];
  const HELPERS = [
    { id: "claude", tint: "orange", at: 0 },
    { id: "codex", tint: "white", at: 0.18 },
    { id: "gravity", tint: "blue", at: 0.36 },
    { id: "copilot", tint: "purple", at: 0.54 },
  ];
  const ASKS = 0.7; // from here on, Codex needs you
  const SAYS = {
    think: "denkt na", read: "leest bestanden", write: "schrijft code", run: "voert tests uit",
    web: "zoekt op het web", wait: "wacht op je antwoord",
  };
  const ORDER = ["think", "read", "web", "write", "run"];

  let picked = null; // the act you clicked, until you scroll on
  let pickedAt = 0;
  let answered = false;
  let glasses = 2;
  let was = {};
  let shown = "";

  // How far through a scene, while it stands still.
  function place() {
    const mid = innerHeight / 2;
    let scene = scenes[0];
    for (const s of scenes) if (s.getBoundingClientRect().top <= mid) scene = s;
    const r = scene.getBoundingClientRect();
    const way = r.height - innerHeight;
    return [scene, way > 0 ? Math.min(Math.max(-r.top / way, 0), 1) : 0];
  }

  function update() {
    const [el, p] = place();
    const name = el.dataset.scene;
    document.body.dataset.scene = name;
    let cast;
    let more = 0;
    let done = false;

    if (name === "start") cast = [{ id: "bolitas", kind: "bolitas", tint: null, moment: "idle" }];

    if (name === "focus") {
      const left = Math.max(0, Math.round(1500 * (1 - p / 0.72)));
      done = left === 0;
      $("clock").textContent = `${String(Math.floor(left / 60)).padStart(2, "0")}:${String(left % 60).padStart(2, "0")}`;
      $("clock-note").textContent = done ? "Klaar. Tijd voor pauze" : left === 1500 ? "Scroll om de tijd te laten lopen" : "Concentreren";
      cast = [{ id: "bolitas", kind: "bolitas", tint: null, moment: done ? "idle" : "focus" }];
    }

    if (name === "water") cast = [{ id: "michi", kind: "michi", tint: null, moment: "idle" }];

    if (name === "code") {
      if (picked !== null && Math.abs(scrollY - pickedAt) > 40) picked = null;
      const act = picked ?? acts[Math.min(Math.floor(p * acts.length), acts.length - 1)].dataset.act;
      for (const b of acts) b.setAttribute("aria-pressed", String(b.dataset.act === act));
      cast = [{ id: "claude", kind: "pixel", tint: "orange", moment: act }];
    }

    if (name === "team") {
      // The last bit of the page belongs to the same scene.
      const q = el.classList.contains("end") ? 1 : p;
      if (q < ASKS) answered = false;
      const beat = calm.matches ? 0 : performance.now() / 1000;
      const on = HELPERS.filter((h) => q >= h.at).map((h) => {
        const i = HELPERS.indexOf(h);
        const asks = h.id === "codex" && q >= ASKS && !answered;
        return { id: h.id, kind: "pixel", tint: h.tint, moment: asks ? "wait" : ORDER[(Math.floor(beat / (2.3 + 0.4 * i)) + 2 * i) % ORDER.length] };
      });
      for (const li of $("team").children) {
        const h = on.find((x) => x.id === li.dataset.id);
        li.classList.toggle("on", !!h);
        if (h) li.lastElementChild.textContent = SAYS[h.moment];
      }
      $("answer").disabled = !on.some((h) => h.moment === "wait");
      cast = on.slice(0, innerWidth < 700 ? 2 : 3);
      more = on.length - cast.length;
    }

    const key = cast.map((c) => c.id + c.moment).join() + more;
    if (key !== shown) {
      shown = key;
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
    requestAnimationFrame(() => { waiting = false; update(); });
  };
  addEventListener("scroll", soon, { passive: true });
  addEventListener("resize", soon);
  setInterval(() => { if (was.name === "team" && !document.hidden) update(); }, 200);
  calm.addEventListener("change", () => { stage.still = calm.matches; stage.dirty = true; soon(); });

  $("acts").addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    picked = b.dataset.act;
    pickedAt = scrollY;
    update();
  });

  function water() {
    $("litres").textContent = (glasses * 0.25).toFixed(2).replace(".", ",");
    $("level").style.transform = `translateY(${76 - glasses * 9}%)`;
  }
  $("drink").addEventListener("click", () => {
    glasses = glasses < 8 ? glasses + 1 : 1;
    water();
    stage.burst("michi", glasses === 8 ? "proud" : "sip");
  });
  water();

  $("answer").addEventListener("click", () => {
    answered = true;
    update();
    stage.burst("codex", "proud");
  });

  addEventListener("pointermove", (e) => { if (e.pointerType === "mouse") stage.lookAt(e.clientX, e.clientY); }, { passive: true });
  const pet = $("pet");
  pet.addEventListener("click", (e) => stage.pet(e.detail ? e.clientX : null));
  stage.onresize = (w, h) => {
    const size = `${Math.round(w)}x${Math.round(h)}`;
    if (pet.dataset.size === size) return;
    pet.dataset.size = size;
    pet.style.width = `${Math.round(w)}px`;
    pet.style.height = `${Math.round(h)}px`;
  };
  update();
  window.stage = stage; // for looking at it by hand
})();
