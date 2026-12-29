// The page with what is new: somebody in the notch, and one on every tile.
(() => {
  "use strict";
  const { Stage, HIGH } = Brimsy;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const night = matchMedia("(prefers-color-scheme: dark)");
  const stage = new Stage(document.getElementById("stage"), { still: calm.matches });
  stage.small = true;
  const edge = () => {
    stage.edge = night.matches ? "rgba(255,255,255,.16)" : "transparent";
    stage.dirty = true;
  };
  night.addEventListener("change", edge);
  edge();
  const be = (id, kind, moment, tint = null) => stage.cast([{ id, kind, tint, moment }]);
  be("bolitas", "bolitas", "idle");
  const tiles = [...document.querySelectorAll(".show canvas")].map((el) => {
    const { kind, moment } = el.dataset;
    const own = new Stage(el, { still: calm.matches, shape: "pill", wide: 118 });
    own.tall(HIGH);
    own.h.v = HIGH;
    own.cast([{ id: kind, kind, tint: null, moment }]);
    // Point at it and it is glad you came.
    el.closest("a").addEventListener("pointerenter", () => own.burst(kind, "petted"));
    return own;
  });
  // The timer on its tile runs.
  const time = document.querySelector(".time");
  let left = 25 * 60;
  setInterval(() => {
    if (document.hidden || calm.matches) return;
    left = left ? left - 1 : 25 * 60;
    time.textContent = `${String(Math.floor(left / 60)).padStart(2, "0")}:${String(left % 60).padStart(2, "0")}`;
  }, 1000);
  const all = [stage, ...tiles];
  addEventListener("pointermove", (e) => {
    if (e.pointerType === "mouse") for (const s of all) if (s.seen) s.lookAt(e.clientX, e.clientY);
  }, { passive: true });
  calm.addEventListener("change", () => {
    for (const s of all) [s.still, s.dirty] = [calm.matches, true];
  });
  // The list of languages closes with Escape or a press elsewhere.
  const langs = document.querySelector(".langs");
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") langs.open = false;
  });
  document.addEventListener("click", (e) => {
    if (!langs.contains(e.target)) langs.open = false;
  });
})();
