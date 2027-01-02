// Bolitas, Michi, Pixel and Boo: the same faces and poses as in the app
// (core/src/visit.rs, core/src/mascot.rs, app/src/mascot.rs), on a canvas.
// The other six, and what they all act out, are in troupe.js.
// A pose is worked out from the time, so any of them can stop halfway and go
// on as something else.
(() => {
  "use strict";
  const { sin, cos, abs, min, max, floor, PI } = Math;
  const TAU = 2 * PI;
  const MORPH = 0.16;
  const ENTER = 0.42;
  const DUCK = 0.18;
  const BLINK = 0.15;
  const H = 30;

  const clamp = (v, a, b) => min(max(v, a), b);
  const smooth = (t) => ((t = clamp(t, 0, 1)), t * t * (3 - 2 * t));
  const mix = (a, b, t) => a + (b - a) * t;
  const fract = (t) => t - floor(t);
  const mod = (t, n) => ((t % n) + n) % n;

  // ---------- poses ----------
  const AWAKE = Object.freeze({
    open: 1, look: 0, asleep: 0, smile: 0, cheeks: 0.75, lookY: 0, mouth: 0, wide: 0, brow: 0,
    bob: 0, sway: 0, tilt: 0, stretch: 0, spin: null, wink: 0,
    // How big it is drawn, and how far from the middle.
    grow: 1, side: 0, rise: 0,
    // What is beside it, what it uses and what it wears: which one, how far
    // along it is and how much of it shows.
    extra: null, extraAt: 0, extraOn: 1, prop: null, propAt: null, propOn: 1, wear: null, wearAt: null, wearOn: 1,
  });
  const HAPPY = Object.freeze({ ...AWAKE, smile: 1, cheeks: 0.9 });
  const MIXED = ["open", "look", "asleep", "smile", "cheeks", "lookY", "mouth", "wide", "brow", "bob", "sway", "tilt", "stretch", "wink", "grow", "side", "rise"];

  // What it holds is swapped on the way: one goes, then the other comes.
  function toward(a, b, t) {
    const OUT = 0.35;
    t = clamp(t, 0, 1);
    const p = { ...b };
    for (const f of ["extra", "prop", "wear"]) {
      const on = `${f}On`, at = `${f}At`;
      if (a[f] === b[f]) p[on] = mix(a[on], b[on], t);
      else if (a[f] && t < OUT) Object.assign(p, { [f]: a[f], [at]: a[at], [on]: a[on] * (1 - t / OUT) });
      else if (a[f]) p[on] = (b[on] * (t - OUT)) / (1 - OUT);
      else p[on] = b[on] * t;
    }
    const k = smooth(t);
    for (const f of MIXED) p[f] = mix(a[f], b[f], k);
    return p;
  }

  const blink = (t) => min(abs(t / (BLINK / 2)), 1);

  function rising(t) {
    const PEEK = 0.55;
    return 1 - (1 - PEEK) * smooth(t / 0.12) - PEEK * smooth((t - 0.24) / (ENTER - 0.24));
  }

  function hops(t, every, high, n) {
    const GROUND = 0.3;
    const i = floor(t / every);
    if (t < 0 || i > n) return [0, 0];
    const u = t / every - i;
    const force = i < n ? 1 - i / n : 0.5;
    if (u < GROUND) return [0, -0.16 * force * sin((PI * u) / GROUND)];
    if (i === n) return [0, 0];
    const v = (u - GROUND) / (1 - GROUND);
    return [-high * force * 4 * v * (1 - v), 0.09 * force * sin(TAU * v) ** 2];
  }

  // Every moment: how long it lasts (none: until told otherwise) and its pose.
  const steady = (t) => blink(mod(t + 1.4, 4.1) - 2);
  const MOMENTS = {
    idle: { pose: (t, look) => ({ ...AWAKE, open: steady(t), look: look[0], lookY: look[1], tilt: 5 * look[0] }) },
    focus: {
      pose: (t) => ({ ...AWAKE, open: steady(t) * 0.8, lookY: 0.9 * smooth(t / 0.3), look: 0.15 * sin(t * 0.7), stretch: 0.02 * sin(t * 1.7) }),
    },
    music: {
      pose: (t) => {
        const on = smooth(t / 0.4), beat = sin(t * 4.5);
        return {
          ...HAPPY, bob: 1.4 * on * abs(beat), sway: 1.8 * on * beat, tilt: 7 * on * beat,
          stretch: -0.05 * on * abs(beat), extra: "note", extraAt: fract(t / 1.5),
        };
      },
    },
    asleep: {
      morph: 0.9, // nobody drops off in a blink
      pose: (t) => {
        const b = mod(t, 4.2);
        const breath = 0.16 * smooth(b / 1.44) * (1 - smooth((b - 1.44) / 2.16));
        return { ...AWAKE, open: 0, asleep: 1, cheeks: 0.5, stretch: breath };
      },
    },
    // Only on the site: waiting for a file, and swallowing it.
    catch: {
      pose: (t, look) => ({ ...AWAKE, mouth: 0.95 * smooth(t / 0.12), wide: 0.5, look: look[0], lookY: look[1], stretch: 0.03 * sin(t * 9) }),
    },
    gulp: {
      secs: 0.7,
      pose: (t) => {
        const [bob, stretch] = hops(t, 0.34, 3.4, 1);
        return { ...HAPPY, cheeks: 1, bob, stretch };
      },
    },
    worried: {
      pose: (t) => ({ ...AWAKE, brow: smooth(t / 0.3), look: 0.8 * sin(t * 2.4), extra: "sweat", extraAt: fract(t / 1.3), cheeks: 0.4 }),
    },
    relieved: {
      secs: 1.8,
      pose: (t) => ({ ...HAPPY, stretch: 0.08 * sin(PI * min(t / 0.9, 1)), extra: "bolt", extraAt: min(t / 1.8, 1) }),
    },
    sip: {
      secs: 2.2,
      pose: (t) => {
        const p = min(t / 2.2, 1);
        if (p < 0.45) return { ...AWAKE, mouth: smooth((p - 0.15) / 0.2), extra: "drop", extraAt: p / 0.45 };
        const u = t - 0.45 * 2.2;
        return toward({ ...AWAKE, mouth: 1 }, { ...HAPPY, stretch: hops(u, 0.6, 0, 0)[1] }, u / MORPH);
      },
    },
    proud: {
      secs: 2.4,
      pose: (t) => {
        const [bob, stretch] = hops(t, 0.45, 4, 4);
        return { ...HAPPY, bob, stretch, extra: "star", extraAt: min(t / 2.4, 1) };
      },
    },
    petted: {
      secs: 1.4,
      pose: (t) => {
        const p = min(t / 1.4, 1);
        return {
          ...HAPPY, cheeks: 1, bob: 0.8 * smooth(p / 0.1) * (1 - p),
          stretch: -0.14 * smooth(t / 0.12) * smooth((0.45 - t) / 0.3), extra: "heart", extraAt: p,
        };
      },
    },
    dizzy: {
      secs: 1.8,
      pose: (t) => {
        const p = min(t / 1.8, 1);
        return {
          ...AWAKE, open: smooth((t - 1.6) / 0.2), spin: t * 1.4,
          sway: 2.2 * sin(t * 6) * (1 - p), tilt: 6 * sin(t * 6 - 0.8) * (1 - p),
        };
      },
    },
    think: work((t, on) => {
      const side = sin(t * 0.9);
      return { look: 0.8 * on * side, lookY: -on, tilt: 7 * on * side, extra: "dots", extraAt: fract(t / 1.6) };
    }),
    read: work((t, on) => {
      const line = fract(t / 1.5);
      const x = line < 0.85 ? line / 0.85 : 1 - smooth((line - 0.85) / 0.15);
      return { look: on * (2 * x - 1), lookY: 0.6 * on, extra: "page", extraAt: 0.5 };
    }),
    write: work((t, on) => {
      const e = fract(t / 1.8) * 1.8;
      const stroke = sin(t * 9) * smooth((e - 0.1) / 0.2) * smooth((1.5 - e) / 0.2);
      return { look: on, lookY: 0.8 * on, tilt: 5 * on, bob: 0.5 * on * stroke, extra: "pencil", extraAt: 0.5 + 0.5 * stroke };
    }),
    run: work((t, on) => ({
      bob: -1.6 * on * abs(sin(t * 7)), tilt: 3 * on * cos(t * 7), stretch: 0.04 * on * sin(t * 14), extra: "prompt", extraAt: fract(t),
    })),
    web: work((t, on) => {
      const side = sin(t * 2.2);
      return { look: on * side, lookY: 0.4 * on * sin(t * 4.4), sway: 1.2 * on * side, extra: "lens", extraAt: 0.5 + 0.5 * side };
    }),
    wait: work((t, on) => {
      const [bob, stretch] = hops(fract(t / 2) * 2, 0.5, 3, 1);
      return { bob: on * bob, stretch: on * stretch, wide: 0.6 * on, extra: "question", extraAt: 0.5 };
    }),
  };
  function work(f) {
    return { pose: (t) => ({ ...AWAKE, open: steady(t), ...f(t, smooth(t / 0.3)) }) };
  }

  // Of the eye on that side: the one that winks closes as in a smile.
  function lids(p, side) {
    const smile = max(p.smile, clamp(p.wink * side, 0, 1) * (1 - p.asleep));
    const shut = clamp(smile + p.asleep, 0, 1);
    const open = p.open * max(1 - 2 * shut, 0);
    return [open, shut > 0.5 ? (clamp(smile - p.asleep, -shut, shut) / shut) * (2 * shut - 1) : 0];
  }

  // ---------- drawing ----------
  const CORAL = "#ff7a59", WATER = "#4ab3ff", ORANGE = "#ff9f0a", GREEN = "#30d158", WHITE = "#f5f5f5";
  const TINT = {
    white: WHITE, orange: "#ff8a3d", yellow: "#ffd24a", green: "#4fd582", blue: "#5aaeff", purple: "#b28dff", pink: "#ff85bc",
  };
  const ACCENT = { orange: "#64d2ff", white: "#6fe8b7", purple: "#6fe8b7", yellow: "#b28dff", green: "#ffd24a", blue: "#ffd24a", pink: "#8fe3ff" };
  const warm = (t) => t === "orange" || t === "pink";
  const ICON = {
    bolt: [new Path2D("M13.4 2.5L5 13.6h6.2l-1.3 7.9L19 10.4h-6.3z"), true],
    note: [new Path2D("M9 18V5.5l11-2V16M3 18a3 3 0 1 0 6 0a3 3 0 1 0-6 0M14 16a3 3 0 1 0 6 0a3 3 0 1 0-6 0"), false],
    drop: [new Path2D("M12 2.8s6.6 7 6.6 11.8a6.6 6.6 0 0 1-13.2 0C5.4 9.8 12 2.8 12 2.8z"), true],
    page: [new Path2D("M7.5 3H14l5 5v11.5a1.5 1.5 0 0 1-1.5 1.5h-10A1.5 1.5 0 0 1 6 19.5v-15A1.5 1.5 0 0 1 7.5 3zM14 3v5h5"), false],
    star: [new Path2D("M12 2.6l2.9 6.3 6.9.8-5.1 4.7 1.4 6.8L12 17.8l-6.1 3.4 1.4-6.8L2.2 9.7l6.9-.8z"), true],
    moon: [new Path2D("M20 14.3A8.4 8.4 0 0 1 9.7 4a8.4 8.4 0 1 0 10.3 10.3z"), true],
    check: [new Path2D("M5 12.5l4.5 4.5L19 7.5"), false],
    heart: [new Path2D("M12 20.5C5 15.6 2.8 12.300 2.800 8.900A4.900 4.900 0 0 1 12 6.700a4.900 4.900 0 0 1 9.200 2.200C21.200 12.300 19 15.600 12 20.500z"), true],
  };

  class Pen {
    constructor(ctx) { this.c = ctx; }
    fade(alpha, draw) {
      if (alpha <= 0.003) return;
      const before = this.c.globalAlpha;
      this.c.globalAlpha = before * min(alpha, 1);
      draw();
      this.c.globalAlpha = before;
    }
    box(cx, cy, w, h, r, color) {
      this.c.fillStyle = color;
      this.c.beginPath();
      this.c.roundRect(cx - w / 2, cy - h / 2, w, h, min(r, w / 2, h / 2));
      this.c.fill();
    }
    dot(x, y, r, color) {
      this.c.fillStyle = color;
      this.c.beginPath();
      this.c.arc(x, y, r, 0, TAU);
      this.c.fill();
    }
    line(x0, y0, x1, y1, color, w) {
      this.c.strokeStyle = color;
      this.c.lineWidth = w;
      this.c.beginPath();
      this.c.moveTo(x0, y0);
      this.c.lineTo(x1, y1);
      this.c.stroke();
    }
    // From twelve o'clock, in turns.
    arc(x, y, r, from, sweep, color, w) {
      this.c.strokeStyle = color;
      this.c.lineWidth = w;
      this.c.beginPath();
      this.c.arc(x, y, r, from * TAU - PI / 2, (from + sweep) * TAU - PI / 2);
      this.c.stroke();
    }
    shape(build, fill, stroke, w) {
      this.c.beginPath();
      build(this.c);
      this.c.closePath();
      if (fill) { this.c.fillStyle = fill; this.c.fill(); }
      if (stroke) { this.c.strokeStyle = stroke; this.c.lineWidth = w; this.c.stroke(); }
    }
    icon(name, x, y, d, color) {
      const [path, filled] = ICON[name];
      this.c.save();
      this.c.translate(x - d / 2, y - d / 2);
      this.c.scale(d / 24, d / 24);
      this.c.fillStyle = this.c.strokeStyle = color;
      this.c.lineWidth = 2;
      filled ? this.c.fill(path) : this.c.stroke(path);
      this.c.restore();
    }
    text(s, x, y, size, weight, color) {
      this.c.font = `${weight} ${size}px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`;
      this.c.textAlign = "center";
      this.c.textBaseline = "middle";
      this.c.fillStyle = color;
      this.c.fillText(s, x, y);
    }
    lid(x, y, bend, color, k) {
      const half = 5.1 * k, sag = 2.8 * k * abs(bend), w = 1.8 * max(k, 0.75);
      if (sag < 0.15) return this.line(x - half, y, x + half, y, color, w);
      const r = (half * half + sag * sag) / (2 * sag);
      const sweep = (2 * Math.asin(min(half / r, 1))) / TAU;
      const [from, side] = bend > 0 ? [1 - sweep / 2, 1] : [0.5 - sweep / 2, -1];
      this.arc(x, y + side * (r - 1.5 * k * abs(bend)), r, from, sweep, color, w);
    }
    spiral(x, y, turns, color, k) {
      if (k <= 0.05) return;
      this.arc(x, y, 4.8 * k, fract(turns), 0.7, color, 1.4);
      this.arc(x, y, 2.2 * k, fract(turns + 0.45), 0.6, color, 1.3);
    }
    // Worried, or the other way round: determined.
    brow(x, y, side, color, k, cross = false) {
      const [up, down] = cross ? [0.9, -1.9] : [-1.5, 0.8];
      this.line(x - side * 3.5 * k, y + up * k, x + side * 3.5 * k, y + down * k, color, 1.4);
    }
    // What `draw` does, turned and scaled around (x, y), which is its (0, 0).
    placed(x, y, turn, k, draw) {
      this.c.save();
      this.c.translate(x, y);
      this.c.rotate(turn);
      this.c.scale(k, k);
      draw();
      this.c.restore();
    }
    // A light that fades towards its edge. `rgb`: "48 209 88".
    glow(x, y, r, rgb, alpha) {
      if (alpha <= 0.003) return;
      const shine = this.c.createRadialGradient(x, y, 0, x, y, r);
      shine.addColorStop(0, `rgb(${rgb} / ${min(alpha, 1)})`);
      shine.addColorStop(0.5, `rgb(${rgb} / ${min(alpha, 1) * 0.32})`);
      shine.addColorStop(1, `rgb(${rgb} / 0)`);
      this.c.fillStyle = shine;
      this.c.fillRect(x - r, y - r, 2 * r, 2 * r);
    }
  }

  const EXTRA_DX = 38;
  const STAYS = new Set(["dots", "page", "pencil", "prompt", "lens", "question", "moon"]);

  function drawExtra(g, x, y, p, hidden) {
    const t = p.extraAt, X = x + EXTRA_DX, up = y + 4 - 8 * t;
    const passing = clamp(min(t, 1 - t) * 6, 0, 1);
    g.fade(STAYS.has(p.extra) ? p.extraOn * (1 - hidden) : min(p.extraOn, passing), () => {
      switch (p.extra) {
        case "drop": return g.icon("drop", x + EXTRA_DX * (1 - t), y - 4 - 6 * sin(PI * t) + 10 * t * t, 10 - 3 * t, WATER);
        case "star": return [-1, 1].forEach((s) => g.icon("star", x + s * EXTRA_DX, up, 10, "#ffd60a"));
        case "sweat": return g.icon("drop", x + 32, y - 7 + 9 * t, 7, WATER);
        case "bolt": return g.icon("bolt", X, y, 10, GREEN);
        case "note": return g.icon("note", X, up, 10, "#e6e6e6");
        case "heart": return g.icon("heart", X, up, 10, "#ff375f");
        case "page": return g.icon("page", X, y, 13, "#e6e6e6");
        case "dots":
          for (let i = 0; i < 3; i++) {
            const lit = clamp(1 - abs(t * 4 - i - 0.5), 0, 1);
            g.fade(0.35 + 0.6 * lit, () => g.dot(X - 4 + 5 * i, y - 1.5 * lit, 1.6, "#fff"));
          }
          return;
        case "pencil": {
          const tip = X - 3 + 5 * t;
          g.line(tip, y + 4.5, tip + 5, y - 3.5, ORANGE, 2.4);
          return g.fade(0.55, () => g.line(X - 5, y + 6.5, tip, y + 6.5, "#fff", 1.2));
        }
        case "prompt":
          g.line(X - 5, y - 4, X - 1, y, GREEN, 1.7);
          g.line(X - 1, y, X - 5, y + 4, GREEN, 1.7);
          if (t < 0.6) g.line(X + 1.5, y + 4, X + 7, y + 4, GREEN, 1.7);
          return;
        case "lens": {
          const lx = X - 2 + 4 * t;
          g.arc(lx, y - 1.5, 3.8, 0, 1, WATER, 1.6);
          return g.line(lx + 2.8, y + 1.3, lx + 6, y + 4.5, WATER, 2);
        }
        case "moon": return g.icon("moon", x + 27, y - 8, 9, "#bf5af2");
        case "question": return g.text("?", X, y, 15, 600, ORANGE);
      }
    });
  }

  const FACES = {
    bolitas(g, x, cy, p, tint) {
      const y = cy - 1, iris = TINT[tint], ink = iris || WHITE;
      for (const s of [-1, 1]) {
        const ex = x + s * 12, [open, bend] = lids(p, s);
        g.fade(p.brow, () => g.brow(ex, y - 7.3, s, ink, 1));
        if (p.spin !== null && open < 0.15) g.spiral(ex, y, p.spin, ink, 1 - open / 0.15);
        else if (open < 0.15) g.lid(ex, y, bend, ink, 1);
        else {
          const r = 5.3 * (1 + 0.2 * p.wide), h = max(2 * r * open, 1.6);
          g.box(ex, y, 2 * r, h, r, WHITE);
          if (open > 0.6) {
            const px = ex + 0.7 + p.look * 1.3, py = y + 0.5 + p.lookY * 1.4;
            if (iris) g.dot(px, py, 3.9, iris);
            g.dot(px, py, 2.4, "#000");
          }
        }
        g.fade(p.cheeks, () => g.box(x + s * 23, y + 6, 5.4, 3, 1.5, CORAL));
      }
      if (p.mouth > 0.05) g.box(x, y + 7.5, 6 * (0.6 + 0.4 * p.mouth), 7 * p.mouth, 4, WHITE);
    },
    michi(g, x, c, p, tint) {
      const y = c + 2.2, fur = TINT[tint] || WHITE;
      const amber = tint === "orange" || tint === "yellow" ? "#a8e05f" : "#ffc857";
      const inner = warm(tint) ? "#ffe3d3" : CORAL;
      for (const s of [-1, 1]) {
        const ear = (a, b, tip, base) => (q) => {
          const tx = x + s * (15 + 2.5 * p.asleep) + p.look * 1.2, ty = y - tip - 1.2 * p.wide + 4 * p.asleep;
          const i = x + s * a, o = x + s * b;
          q.moveTo(i, y - base);
          q.quadraticCurveTo((i + tx) / 2, y - base - 3.5, tx, ty);
          q.quadraticCurveTo(o + s * 0.6, (ty + y - base) / 2, o, y - base + 2.5);
          q.quadraticCurveTo((i + o) / 2, y - base - 1, i, y - base);
        };
        g.shape(ear(6, 18.5, 13.8, 6.4), fur, fur, 0.8);
        g.fade(0.85, () => g.shape(ear(10, 16.6, 11, 7), inner));
        const ex = x + s * 9.8, ey = y + 0.6, [open, bend] = lids(p, s);
        g.fade(p.brow, () => g.brow(ex, ey - 6.1, s, amber, 0.9));
        if (p.spin !== null && open < 0.15) g.spiral(ex, ey, p.spin, amber, 0.95 * (1 - open / 0.15));
        else if (open < 0.15) g.lid(ex, ey, bend, amber, 0.92);
        else {
          const r = 4.9 * (1 + 0.16 * p.wide), h = max(2 * r * open, 1.6);
          g.box(ex, ey, 2 * r, h, r, amber);
          if (open > 0.5) g.box(ex + p.look * 1.5, ey + p.lookY * 1.2, 2.1 + 3.4 * p.wide, min(7.2 * open, h - 1), 3, "#000");
        }
        const droop = 1.5 * p.asleep - 1.2 * p.smile;
        g.fade(0.8 * p.cheeks, () => {
          for (const [a, b] of [[3.6, 2.2], [5.8, 6.6]]) g.line(x + s * 17.5, y + a, x + s * 25, y + b + droop, WHITE, 1);
        });
      }
      const nx = x + p.look * 0.6, ny = y + 4.6;
      g.shape((q) => {
        q.moveTo(nx - 2, ny);
        q.quadraticCurveTo(nx, ny - 0.8, nx + 2, ny);
        q.quadraticCurveTo(nx + 1.2, ny + 1.8, nx, ny + 2);
        q.quadraticCurveTo(nx - 1.2, ny + 1.8, nx - 2, ny);
      }, CORAL);
      if (p.mouth > 0.05) g.box(nx, ny + 2.4 + 2.2 * p.mouth, 3 + 2 * p.mouth, 4.4 * p.mouth, 3, WHITE);
      else g.fade(0.8, () => [-1, 1].forEach((s) => g.arc(nx + s * 1.7, ny + 2.2, 1.7, 0.25, 0.5, WHITE, 1)));
    },
    pixel(g, x, c, p, tint) {
      const y = c + 1.6, shell = TINT[tint] || "#ebebeb", screen = ACCENT[tint] || "#64d2ff";
      g.c.strokeStyle = shell;
      g.c.lineWidth = 1.6;
      g.c.beginPath();
      g.c.roundRect(x - 21, y - 9, 42, 18, 6);
      g.c.stroke();
      const light = { question: ORANGE, heart: "#ff375f", prompt: GREEN, bolt: GREEN }[p.extra] || screen;
      const tx = x - p.look * 1.2, ty = y - 12.6;
      g.line(x, y - 9, tx, ty, shell, 1.4);
      g.fade(1 - 0.65 * p.asleep, () => g.dot(tx, ty, 1.9 + 0.5 * p.wide, light));
      const dim = 1 - 0.35 * p.asleep;
      for (const s of [-1, 1]) {
        const ex = x + s * 9 + p.look * 2.4, ey = y - 0.8 + p.lookY * 1.6, [open, bend] = lids(p, s);
        g.fade(p.brow, () => g.brow(ex, y - 6.2, s, screen, 0.85));
        g.fade(dim, () => {
          if (p.spin !== null && open < 0.15) g.spiral(ex, ey, p.spin, screen, 0.9 * (1 - open / 0.15));
          else if (open < 0.15) {
            const [m, e] = bend > 0 ? [-2.2 * bend, 1.6 * bend] : [-0.7 * bend, 0.7 * bend];
            for (const q of [-1, 1]) g.line(ex + q * 4, ey + e, ex, ey + m, screen, 2);
          } else {
            const k = 1 + 0.14 * p.wide;
            g.box(ex, ey, 7.6 * k, max(8.6 * k * open, 2), 2.2, screen);
          }
        });
        g.fade(p.cheeks, () => g.box(x + s * 23.6, y, 2.6, 7, 1.3, warm(tint) ? "#ffd24a" : CORAL));
      }
      g.fade(dim * (0.55 + 0.4 * p.mouth), () => g.box(x + p.look, y + 5.9, 5 + 2 * p.mouth, 1.2 + 2.2 * p.mouth, 2, screen));
    },
    boo(g, x, c, p, tint) {
      const y = c + 0.4, sheet = TINT[tint] || WHITE;
      const l = x - 12, r = x + 12, bottom = y + 10.2, trail = -1.6 * p.look;
      g.shape((q) => {
        q.moveTo(l + trail, bottom);
        q.quadraticCurveTo(l, bottom - 5, l, y + 0.6);
        q.arc(x, y + 0.6, 12, PI, TAU);
        q.quadraticCurveTo(r, bottom - 5, r + trail, bottom);
        for (let i = 0; i < 3; i++) {
          const from = r + trail - 8 * i;
          q.quadraticCurveTo(from - 4, bottom - 5.5, from - 8, bottom);
        }
      }, sheet, sheet, 1);
      const fx = x + p.look * 2.6, fy = y - 2.4 + p.lookY * 1.8;
      for (const s of [-1, 1]) {
        const ex = fx + s * 4.7, [open, bend] = lids(p, s);
        if (p.spin !== null && open < 0.15) g.spiral(ex, fy, p.spin, "#000", 0.62 * (1 - open / 0.15));
        else if (open < 0.15) g.lid(ex, fy, bend, "#000", 0.6);
        else g.box(ex, fy, 4.4 * (1 + 0.2 * p.wide), max(6.2 * (1 + 0.2 * p.wide) * open, 1.4), 3, "#000");
        g.fade(p.cheeks, () => g.box(fx + s * 7.4, fy + 4.6, 3.6, 2.2, 1.1, warm(tint) ? "#d63a2b" : CORAL));
      }
      g.box(fx, fy + 5.4 + 1.7 * p.mouth, 2.6 + 1.6 * p.mouth, 2 + 3.4 * p.mouth, 3, "#000");
    },
  };

  // What the mascots use and wear, and where each has its eyes, ears and mouth.
  const PROPS = {}, WEAR = {}, FRAME = {};

  // Stretched and tilted from the chin: the weight stays down.
  // `high`: how high the notch is around it.
  function drawMascot(g, x, p, kind, tint, hidden, high = H) {
    const cy = high / 2, { c } = g;
    c.save();
    c.translate(x + p.side, cy + p.rise);
    c.scale(p.grow, p.grow);
    c.translate(-x, -cy);
    const wears = (behind) => p.wear && g.fade(min(p.wearOn * 2.5, 1), () => WEAR[p.wear]?.(g, x + p.sway, cy + p.bob - 12 * (1 - p.wearOn), p, kind, behind));
    if (p.extra) drawExtra(g, x, cy, p, hidden);
    const low = (kind === "bolitas" ? 0.8 : 0.95) * high * hidden;
    const uses = (behind) => p.prop && g.fade(p.propOn * (1 - hidden), () => PROPS[p.prop](g, x, cy, p, behind, FRAME[kind], high));
    const bx = x + p.sway, by = cy + 8;
    uses(true);
    c.save();
    c.translate(bx, by + low);
    c.rotate((p.tilt * PI) / 180);
    c.scale(1 - 0.7 * p.stretch, 1 + p.stretch);
    c.translate(-bx, -by);
    FACES[kind](g, x + p.sway, cy + p.bob, p, tint);
    wears();
    if (p.asleep > 0.99) g.fade(0.6, () => g.text("z", x + (p.extra === "moon" ? 34 : 32), cy - (p.extra === "moon" ? 15 : 8), 8, 400, "#fff"));
    c.restore();
    uses(false);
    c.restore();
  }

  // ---------- one mascot, and the notch they live in ----------
  const ANSWERS = new Set(["sip", "petted", "dizzy", "gulp", "relieved"]);

  class Actor {
    constructor(who, now) {
      Object.assign(this, who);
      this.t0 = now + ENTER;
      this.before = AWAKE;
      this.up = { from: 1, to: 0, t0: now };
      this.x = this.to = NaN;
      this.pets = [];
    }
    hidden(now) {
      const { from, to, t0 } = this.up, t = now - t0;
      if (to === 0 && from === 1) return t < 0 ? 1 : rising(t);
      return mix(from, to, smooth(t / DUCK));
    }
    pose(now, look) {
      const t = max(now - this.t0, 0);
      const { pose, morph = MORPH } = MOMENTS[this.moment];
      return toward(this.before, pose(t, look), t / morph);
    }
    act(moment, now, look, then = null, secs = null) {
      // One moment nobody knows would stop the whole stage.
      if (!MOMENTS[moment]) return;
      if (this.moment === moment && !MOMENTS[moment].secs) return;
      this.before = this.pose(now, look);
      this.moment = moment;
      this.t0 = now;
      this.then = then;
      this.secs = secs ?? MOMENTS[moment].secs;
    }
    // What it is meant to be doing. What answers a click is finished first;
    // anything else gives way at once.
    keep(moment, now, look) {
      if (this.then === moment) return;
      if (this.then !== null && ANSWERS.has(this.moment)) this.then = moment;
      else this.act(moment, now, look);
    }
    // A short act now, and then back to what it was doing.
    burst(moment, now, look, secs) {
      this.act(moment, now, look, this.then ?? this.moment, secs);
    }
    show(on, now) {
      const to = on ? 0 : 1;
      if (this.up.to !== to) this.up = { from: this.hidden(now), to, t0: now };
    }
    tick(now, look) {
      if (this.then !== null && now - this.t0 >= this.secs) this.act(this.then, now, look);
    }
  }

  const ALONE = 150, CELL = 80, EDGE = 14, MORE = 22;

  // The canvas of the notch is this much higher than the notch usually is.
  const ROOM = 1.45;

  class Stage {
    // `shape`: the notch, a "hill" that rises from below, or a loose "pill".
    constructor(canvas, { still = false, shape = "notch", wide = ALONE, bare = false, sharp = 1.35 } = {}) {
      this.sharp = sharp;
      this.bare = bare;
      this.canvas = canvas;
      this.g = new Pen(canvas.getContext("2d"));
      this.still = still;
      this.small = false;
      this.shape = shape;
      this.wide = wide;
      this.zoom = 1;
      this.away = { v: 0, speed: 0, to: 0 };
      this.seen = true;
      this.actors = [];
      this.more = 0;
      this.look = [0, 0];
      this.aim = [0, 0];
      this.w = { v: wide, speed: 0, to: wide };
      this.k = { v: 0, speed: 0, to: 0 };
      this.h = { v: H, speed: 0, to: H };
      this.edge = "transparent";
      this.last = 0;
      this.onresize = null;
      this.resize();
      new ResizeObserver(() => this.resize()).observe(canvas);
      // Nobody moves where nobody looks.
      new IntersectionObserver((e) => {
        this.seen = e.at(-1).isIntersecting;
        this.wake();
      }).observe(canvas);
      document.addEventListener("visibilitychange", () => this.wake());
      this.wake();
    }
    // Every frame while something moves; ten looks a second once nothing has for
    // a moment, until an eye blinks; and none at all where nobody can see it.
    wake() {
      this.quiet = 0;
      clearTimeout(this.nap);
      this.raf ||= requestAnimationFrame(this.loop);
    }
    loop = (ms) => {
      this.raf = 0;
      if (!this.seen || this.off || document.hidden) return;
      this.quiet = this.frame(ms / 1000) ? 0 : this.quiet + 1;
      if (this.still) return;
      if (this.quiet > 12) this.nap = setTimeout(() => (this.raf ||= requestAnimationFrame(this.loop)), 90);
      else this.raf = requestAnimationFrame(this.loop);
    };
    set dirty(on) {
      this.stale = on;
      if (on) this.wake();
    }
    get dirty() { return this.stale; }
    // Put away for a while, with whatever it sits in.
    rest(on) {
      if (this.off === on) return;
      this.off = on;
      this.wake();
    }
    get now() { return performance.now() / 1000; }
    resize() {
      // Its own size, whatever it is scaled to at the moment; and a bit sharper, for when that is larger.
      const dpr = min((window.devicePixelRatio || 1) * this.sharp, 4), r = { width: this.canvas.clientWidth, height: this.canvas.clientHeight };
      this.size = [r.width, r.height];
      this.dpr = dpr;
      this.canvas.width = Math.round(r.width * dpr);
      this.canvas.height = Math.round(r.height * dpr);
      this.fit();
      this.k.v = this.k.to;
      this.dirty = true;
    }
    // As big as fits, and never taller than its place.
    fit() {
      if (this.shape !== "notch") {
        this.k.to = this.size[0] / (this.wide + (this.shape === "hill" ? 20 : 0));
        return;
      }
      const alone = this.w.to <= ALONE;
      const high = this.size[1] / (this.h.to > H ? 1 : ROOM);
      this.k.to = min((high - 4) / this.h.to, (this.size[0] * (alone && this.size[0] > 760 ? 0.62 : 0.98)) / (this.w.to + 24));
      if (this.small) this.k.to = min(this.k.to, 1.5);
      this.k.to *= this.zoom;
    }
    // Room above their heads, for what they act out.
    tall(high = H) {
      if (this.h.to === high) return;
      this.h.to = high;
      this.fit();
      this.dirty = true;
    }
    // Who is on, in order: [{ id, kind, tint, moment }]. The rest duck out.
    cast(list, more = 0) {
      const now = this.now;
      for (const a of this.actors) if (!list.some((w) => w.id === a.id)) a.show(false, now);
      const leaving = this.actors.some((a) => a.up.to === 1);
      for (const who of list) {
        const a = this.actors.find((x) => x.id === who.id);
        if (a) {
          a.show(true, now);
          a.tint = who.tint;
          a.keep(who.moment, now, this.look);
        } else {
          const fresh = new Actor({ then: null, ...who }, now + (leaving ? DUCK : 0));
          this.actors.push(fresh);
        }
      }
      const order = new Map(list.map((w, i) => [w.id, i]));
      const n = list.length;
      this.more = more;
      const room = more ? MORE : 0;
      for (const a of this.actors) {
        const i = order.get(a.id);
        if (i === undefined) continue;
        a.to = n === 1 && !more ? 0 : (i - (n - 1) / 2) * CELL - 6 - room / 2;
        if (Number.isNaN(a.x)) a.x = a.to;
      }
      this.w.to = n < 2 && !more ? this.wide : n * CELL + 2 * EDGE + room;
      this.fit();
      this.dirty = true;
    }
    find(id) { return this.actors.find((a) => a.id === id); }
    burst(id, moment, secs) {
      const a = this.find(id);
      if (a && !this.still) a.burst(moment, this.now, this.look, secs);
      this.wake();
    }
    // Out of the way, or back.
    aside(on) {
      this.away.to = on ? 1 : 0;
      this.dirty = true;
    }
    zoomTo(zoom) {
      if (zoom === this.zoom) return;
      this.zoom = zoom;
      this.fit();
      this.dirty = true;
    }
    // A pat for the nearest one; too many make it dizzy.
    pet(clientX) {
      const r = this.canvas.getBoundingClientRect(), now = this.now;
      const x = clientX === null ? 0 : (clientX - r.left - r.width / 2) / this.k.v;
      const here = this.actors.filter((a) => a.up.to === 0).sort((a, b) => abs(a.x - x) - abs(b.x - x))[0];
      if (!here || (here.moment === "dizzy" && here.then !== null)) return null;
      here.pets = here.pets.filter((t) => now - t < 2.5).concat(now);
      const dizzy = here.pets.length >= 4;
      if (dizzy) here.pets = [];
      if (!this.still) here.burst(dizzy ? "dizzy" : "petted", now, this.look);
      this.wake();
      return here.id;
    }
    // Where the pointer is, from the middle of the notch.
    lookAt(x, y) {
      const r = this.canvas.getBoundingClientRect();
      this.aim = [clamp((x - r.left - r.width / 2) / 420, -1, 1), clamp((y - r.top - r.height / 2) / 360, -1, 1)];
      this.wake();
    }
    frame(now) {
      const dt = min(now - this.last, 0.05);
      this.last = now;
      if (this.still && !this.dirty) return false;
      if (this.dirty) this.drawn = "";
      this.dirty = false;
      const ease = 1 - Math.exp(-dt * 11);
      for (const i of [0, 1]) this.look[i] = mix(this.look[i], this.aim[i], ease);
      for (const s of [this.w, this.k, this.h, this.away]) {
        if (this.still) { s.v = s.to; continue; }
        // A spring that keeps its speed when it is sent elsewhere.
        for (let i = 0; i < 4; i++) {
          s.speed += ((s.to - s.v) * 330 - s.speed * 31) * (dt / 4);
          s.v += s.speed * (dt / 4);
        }
      }
      for (const a of this.actors) {
        a.tick(now, this.look);
        a.x = this.still ? a.to : mix(a.x, a.to, 1 - Math.exp(-dt * 13));
      }
      this.actors = this.actors.filter((a) => a.up.to === 0 || (!this.still && a.hidden(now) < 0.999));
      return this.draw(now);
    }
    // The outline, once to fill and once for the edge.
    outline(w, h, open) {
      const { c } = this.g, r = min(14, h / 2);
      c.beginPath();
      if (this.shape === "pill") return c.roundRect(-w / 2, 0, w, h, r);
      if (this.shape === "hill") {
        const low = this.size[1] / this.k.v, s = 9;
        c.moveTo(-w / 2 - s, low);
        c.arcTo(-w / 2, low, -w / 2, low - s, s);
        c.arcTo(-w / 2, 0, 0, 0, r);
        c.arcTo(w / 2, 0, w / 2, r, r);
        c.arcTo(w / 2, low, w / 2 + s, low, s);
        return;
      }
      const s = min(10, h / 3);
      if (!open) {
        c.moveTo(-w / 2 - s, -1);
        c.lineTo(-w / 2 - s, 0);
        c.arcTo(-w / 2, 0, -w / 2, s, s);
      } else c.moveTo(-w / 2, s);
      c.arcTo(-w / 2, h, -w / 2 + r, h, r);
      c.arcTo(w / 2, h, w / 2, h - r, r);
      c.lineTo(w / 2, s);
      if (!open) {
        c.arcTo(w / 2, 0, w / 2 + s, 0, s);
        c.lineTo(w / 2 + s, -1);
      }
    }
    draw(now) {
      const { c } = this.g, k = this.k.v, away = clamp(this.away.v, 0, 1);
      // Out of the way it is a thin line, as in the app.
      const w = mix(this.w.v, 120, away), h = mix(this.h.v, 2, away);
      const cast = [];
      for (const a of this.actors) {
        const hidden = this.still ? 0 : a.hidden(now);
        if (hidden > 0.999) continue;
        cast.push([a, hidden, this.still ? MOMENTS[a.moment].pose(0.9, [0, 0]) : a.pose(now, this.look)]);
      }
      // The same picture as before needs no drawing.
      const fine = (v) => (typeof v === "number" ? Math.round(v * 250) : Array.isArray(v) ? v.map(fine).join(",") : v);
      const all = [k, w, h, away].map(fine).join() + cast.map(([a, hidden, pose]) => [a.kind, a.tint, a.x, hidden, ...Object.values(pose)].map(fine).join()).join("|");
      if (all === this.drawn) return false;
      this.drawn = all;
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.clearRect(0, 0, this.canvas.width, this.canvas.height);
      c.setTransform(k * this.dpr, 0, 0, k * this.dpr, (this.size[0] / 2) * this.dpr, 0);
      c.lineCap = c.lineJoin = "round";
      this.outline(w, h, false);
      c.fillStyle = "#000";
      // In a notch that is there already, only the one who lives in it is drawn.
      if (!this.bare) c.fill();
      if (this.shape === "notch") this.outline(w, h, true);
      c.strokeStyle = this.edge;
      c.lineWidth = 1 / k;
      c.stroke();
      c.save();
      c.beginPath();
      if (this.shape === "hill") c.rect(-w / 2, 0, w, this.size[1]);
      else c.roundRect(-w / 2, this.shape === "pill" ? 0 : -2, w, h + (this.shape === "pill" ? 0 : 2), this.shape === "pill" ? 14 : [0, 0, min(14, h / 2), min(14, h / 2)]);
      c.clip();
      if (away > 0.001) c.globalAlpha = 1 - away;
      for (const [a, hidden, pose] of cast) drawMascot(this.g, a.x, pose, a.kind, a.tint, hidden, this.h.v);
      if (this.more) this.g.fade(0.65, () => this.g.text(`+${this.more}`, w / 2 - 21, this.h.v / 2, 12, 600, "#fff"));
      c.restore();
      this.onresize?.(w * k, h * k);
      return true;
    }
  }

  window.Brimsy = {
    Stage, MOMENTS, toward, TINT, FACES, PROPS, WEAR, FRAME, AWAKE, HAPPY, ACCENT, H,
    kit: { clamp, smooth, mix, fract, mod, hops, steady, lids, warm, CORAL, ORANGE, GREEN, WHITE },
  };
})();
