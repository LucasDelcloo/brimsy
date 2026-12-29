// The other six, Kero, Ollie, Nimbi, Spike, Pinchy and Bibi, and what the ten of
// them act out when something happens: the same drawings and scenes as in the app
// (app/src/mascot/*.rs, app/src/props.rs, core/src/scenes.rs). In the app a scene
// plays once; here it goes round for as long as you look at it.
(() => {
  "use strict";
  const { FACES, PROPS, WEAR, FRAME, MOMENTS, TINT, ACCENT, AWAKE, HAPPY, kit } = Brimsy;
  const { clamp, smooth, fract, mod, hops, steady, lids, warm, CORAL, ORANGE, GREEN, WHITE } = kit;
  const { sin, cos, abs, min, max, PI } = Math;
  const TAU = 2 * PI;
  const BLUE = "#0a84ff", RED = "#ff453a", PURPLE = "#bf5af2", GOLD = "#ffd60a";
  const arc = (t) => max(sin(PI * clamp(t, 0, 1)), 0);

  // ---------- parts of a face ----------
  const spiral = (g, p, x, y, open, ink, k) => g.spiral(x, y, p.spin, ink, k * (1 - open / 0.15));
  const brow = (g, p, x, y, s, ink, k) => g.fade(abs(p.brow), () => g.brow(x, y, s, ink, k, p.brow < 0));
  const blushes = (g, p, x, y, dx, w, h, color, k = 1) =>
    g.fade(k * p.cheeks, () => [-1, 1].forEach((s) => g.box(x + s * dx, y, w, h, h / 2, color)));

  // A white eye with a pupil and its glint.
  function whiteEye(g, p, x, y, s, r, pupil, line, tint) {
    const [open, bend] = lids(p, s), k = r / 6;
    if (p.spin !== null && open < 0.15) return spiral(g, p, x, y, open, line, k);
    if (open < 0.15) return g.lid(x, y, bend, line, k);
    const R = r * (1 + 0.14 * p.wide), h = max(2 * R * open, 1.5);
    if (tint === "white") g.box(x, y, 2 * R + 1.4, h + 1.4, R + 0.7, "#9aa7ba");
    g.box(x, y, 2 * R, h, R, "#fff");
    if (open <= 0.55) return;
    const px = x + p.look * 0.32 * R, py = y + p.lookY * 0.3 * R;
    g.dot(px, py, pupil, "#000");
    g.dot(px + 0.32 * pupil, py - 0.32 * pupil, 0.32 * pupil, "#fff");
  }
  // A dark eye on a light face.
  function bead(g, p, x, y, s, w, high, dark) {
    const [open, bend] = lids(p, s), k = 1 + 0.18 * p.wide;
    if (p.spin !== null && open < 0.15) return spiral(g, p, x, y, open, dark, 0.6);
    if (open < 0.15) return g.lid(x, y, bend, dark, 0.6);
    g.box(x, y, w * k, max(high * k * open, 1.3), w, dark);
    if (open > 0.55) g.dot(x + 0.7, y - 0.8 * k, 0.8, "#fff");
  }
  // A closed mouth: the more worried, the more it turns down.
  function smile(g, p, x, y, r, ink, width) {
    const sag = 0.18 * r * (1 - 1.7 * max(p.brow, 0)), mid = y + 0.82 * r;
    g.c.strokeStyle = ink;
    g.c.lineWidth = width;
    g.c.beginPath();
    g.c.moveTo(x - 0.77 * r, mid - sag);
    g.c.quadraticCurveTo(x, mid + 3 * sag, x + 0.77 * r, mid - sag);
    g.c.stroke();
  }
  const mouth = (g, p, x, y, w, h, ink) => g.box(x, y, w, h, min(w, h) / 2, ink);
  // Between two colours, "#rrggbb".
  function blend(a, b, t) {
    const part = (c, i) => parseInt(c.slice(i, i + 2), 16);
    return `rgb(${[1, 3, 5].map((i) => Math.round(part(a, i) + (part(b, i) - part(a, i)) * t)).join(" ")})`;
  }

  // ---------- the six ----------
  FACES.kero = (g, x, c, p, tint) => {
    const dark = "#0d1a12", y = c + 3.2, skin = TINT[tint] || "#58d678";
    g.box(x, y + 1.4, 34, 15.2, 7.6, skin);
    g.fade(0.28, () => g.box(x, y + 5.6, 20, 4.6, 2.3, "#fff"));
    for (const s of [-1, 1]) {
      const ex = x + s * 10.2, ey = y - 6 - 0.8 * p.wide + 1.1 * p.asleep;
      g.dot(ex, ey, 6.2, skin);
      whiteEye(g, p, ex, ey, s, 4.3, 2.2, dark, tint);
      brow(g, p, ex, ey - 7.6, s, skin, 0.8);
    }
    blushes(g, p, x, y + 2.4, 11.8, 5, 2.6, warm(tint) ? "#ffd24a" : CORAL);
    const mx = x + p.look * 0.8;
    if (p.mouth <= 0.05) return smile(g, p, mx, y - 2.4, 6.8, dark, 1.4);
    const w = 5.6 + 3.4 * p.mouth;
    mouth(g, p, mx, y + 2.5, w, 2 + 4.4 * p.mouth, dark);
    mouth(g, p, mx, y + 2.7 + 0.9 * p.mouth, w * 0.62, max(1.6 * p.mouth, 0.8), CORAL);
  };

  FACES.ollie = (g, x0, c, p, tint) => {
    const dark = "#1a1410", y = c + 2.2, plume = TINT[tint] || "#c8a684";
    const disc = !tint ? "#f7ebdd" : tint === "white" ? "#cbd5e3" : "#f5f5f5";
    const gold = tint === "yellow" || tint === "orange" ? CORAL : "#ffb830";
    for (const s of [-1, 1]) {
      const tx = x0 + s * (13.8 + 2.6 * p.asleep) + p.look, ty = y - 12.2 - p.wide + 3.8 * p.asleep;
      const near = x0 + s * 4.5, far = x0 + s * 13.5;
      g.shape((q) => {
        q.moveTo(near, y - 6.8);
        q.quadraticCurveTo((near + tx) / 2, y - 11.2, tx, ty);
        q.quadraticCurveTo(far + s * 1.2, (ty + y - 5.5) / 2, far, y - 4.2);
      }, plume);
    }
    g.box(x0, y + 0.6, 28.6, 20.2, 10.1, plume);
    const x = x0 + p.look * 1.2;
    for (const s of [-1, 1]) g.dot(x + s * 6.2, y - 0.8, 7, disc);
    for (const s of [-1, 1]) {
      const ex = x + s * 6.2 + p.look * 0.9, ey = y - 1 + p.lookY * 1.1, [open, bend] = lids(p, s);
      brow(g, p, ex, ey - 5.4, s, dark, 0.8);
      if (p.spin !== null && open < 0.15) spiral(g, p, ex, ey, open, dark, 0.68);
      else if (open < 0.15) g.lid(ex, ey, bend, dark, 0.68);
      else {
        const r = 3.8 * (1 + 0.16 * p.wide);
        g.box(ex, ey, 2 * r, max(2 * r * open, 1.5), r, dark);
        if (open > 0.55) g.dot(ex + 1 + p.look * 0.5, ey - 1 + p.lookY * 0.5, 1.1, "#fff");
      }
    }
    blushes(g, p, x, y + 3.8, 10.4, 3.2, 1.8, CORAL, 0.6);
    const bx = x + p.look * 0.4, by = y + 3.2;
    if (p.mouth > 0.05) g.box(bx, by + 2, 3 + 1.4 * p.mouth, 2.2 + 2.8 * p.mouth, 1.6, dark);
    const top = by - 0.8 * p.mouth;
    g.shape((q) => {
      q.moveTo(bx, top - 1.6);
      q.lineTo(bx + 2.4, top + 0.6);
      q.lineTo(bx, top + 3);
      q.lineTo(bx - 2.4, top + 0.6);
    }, gold);
  };

  // Grey, and with a bolt, when something is wrong.
  FACES.nimbi = (g, x, c, p, tint) => {
    const dark = "#1e2636", y = c + 2.2, gloom = abs(p.brow);
    const cloud = blend(TINT[tint] || "#f2f6ff", "#7f93b0", 0.65 * gloom);
    g.fade((gloom - 0.25) / 0.75, () =>
      g.shape((q) => [[1.2, 6.4], [-1.4, 9.4], [0.4, 9.4], [-1, 12.2], [2.4, 8.6], [0.6, 8.6]].forEach(([a, b]) => q.lineTo(x + a, y + b)), "#ffd24a"));
    g.box(x, y + 3, 32, 10.2, 5.1, cloud);
    for (const [a, b, r] of [[-11.6, 0.8, 7.2], [11.6, 0.8, 7.2], [-5.2, -3.6, 7.8], [5.6, -2.8, 7], [0.4, -4.6, 7.4]]) g.dot(x + a, y + b, r, cloud);
    const fx = x + p.look * 2.4, fy = y + 0.2 + p.lookY * 1.2;
    for (const s of [-1, 1]) {
      brow(g, p, fx + s * 5.8, fy - 4.2, s, dark, 0.64);
      bead(g, p, fx + s * 5.8, fy, s, 3.6, 4.4, dark);
    }
    blushes(g, p, fx, fy + 2.8, 9.8, 4, 2.2, warm(tint) ? "#ffd24a" : "#ff8fa3", 0.85);
    if (p.mouth > 0.05) mouth(g, p, fx, fy + 3.8, 3 + 2 * p.mouth, 1.6 + 3 * p.mouth, dark);
    else smile(g, p, fx, fy + 1, 3, dark, 1.25);
  };

  FACES.spike = (g, x, c, p, tint) => {
    const dark = "#1e1510", y = c + 3.2, quills = TINT[tint] || "#8d6348", cream = tint === "white" ? "#e5d2ba" : "#f6e4cc";
    const curl = 0.6 * p.asleep + 0.45 * max(p.brow, 0);
    for (let i = 0; i < 9; i++) {
      const turn = PI * (-1.06 + (1.12 * i) / 8), sn = sin(turn), cs = cos(turn), len = 15.6 - curl + (i % 2 ? -0.4 : 0.8);
      const rx = x + cs * 9.5, ry = y + 1.2 + sn * 8.2;
      g.shape((q) => {
        q.moveTo(rx - sn * 3.1, ry + cs * 3.1);
        q.lineTo(x + cs * len, y + 1 + sn * (len - 1.2) + 1.2 * curl);
        q.lineTo(rx + sn * 3.1, ry - cs * 3.1);
      }, quills);
    }
    g.box(x, y + 0.4, 26.2, 17.6, 8.8, quills);
    for (const s of [-1, 1]) {
      const ey = y - 4.4 + 1.4 * p.asleep;
      g.dot(x + s * 8.8, ey, 3, cream);
      g.dot(x + s * 8.8, ey, 1.5, CORAL);
    }
    g.box(x, y + 1.8, 22.4, 15, 7.5, cream);
    const fx = x + p.look * 1.8, fy = y + 0.2 + p.lookY;
    for (const s of [-1, 1]) {
      brow(g, p, fx + s * 5, fy - 4, s, dark, 0.58);
      bead(g, p, fx + s * 5, fy, s, 3.4, 4.2, dark);
    }
    blushes(g, p, fx, fy + 2.8, 8.2, 3.4, 1.9, CORAL, 0.75);
    const nx = fx + p.look * 0.5, ny = fy + 2.2;
    g.dot(nx, ny, 2, dark);
    g.fade(0.65, () => g.dot(nx + 0.6, ny - 0.6, 0.55, "#fff"));
    if (p.mouth > 0.05) mouth(g, p, nx, ny + 3.2, 2.8 + 1.8 * p.mouth, 1.4 + 2.6 * p.mouth, dark);
    else smile(g, p, nx, ny + 0.8, 2.7, dark, 1.15);
  };

  FACES.pinchy = (g, x, c, p, tint) => {
    const dark = "#1a0d0c", y = c + 3.6, shell = TINT[tint] || "#ff594f";
    // In time with what is beside it, and still when nothing is.
    const beat = p.extra ? abs(sin(p.extraAt * TAU)) * p.extraOn : 0;
    const gape = (1 - p.asleep) * (0.37 + 0.26 * beat + 0.34 * p.wide);
    for (const s of [-1, 1]) {
      for (const [a, b, d, e] of [[10.5, 4.4, 14.8, 7.2], [12.2, 2.2, 16.5, 4.6]]) g.line(x + s * a, y + b, x + s * d, y + e, shell, 1.8);
      const cx = x + s * (18.8 + 0.6 * p.asleep), cy = y - 2.6 + 3.8 * p.asleep - p.wide;
      g.line(x + s * 11.8, y + 0.4, cx, cy + 1.8, shell, 2.4);
      // A disc without a slice.
      const aim = -PI / 2 - s * (0.35 - 0.45 * p.asleep);
      if (gape < 0.02) g.dot(cx, cy, 4.7, shell);
      else g.shape((q) => { q.moveTo(cx, cy); q.arc(cx, cy, 4.7, aim + gape, aim - gape + TAU); }, shell);
    }
    const line = tint === "white" || tint === "yellow" ? dark : WHITE;
    for (const s of [-1, 1]) {
      const ex = x + s * 6.6 + p.look * 1.4, ey = y - 7.8 - 0.9 * p.wide + 0.8 * p.asleep;
      g.line(x + s * 5.6, y - 3, ex, ey, shell, 2.4);
      g.dot(ex, ey, 4.3, shell);
      whiteEye(g, p, ex, ey, s, 3.2, 1.6, line, tint);
      brow(g, p, ex, ey - 5.6, s, shell, 0.65);
    }
    g.box(x, y + 1.2, 26.2, 13.6, 6.8, shell);
    const mx = x + p.look * 0.9;
    blushes(g, p, mx, y + 1.6, 7.8, 3.8, 2, tint === "yellow" ? CORAL : "#ffd24a", 0.55);
    if (p.mouth > 0.05) mouth(g, p, mx, y + 2.4, 3.6 + 2.4 * p.mouth, 1.8 + 3.4 * p.mouth, dark);
    else smile(g, p, mx, y - 1.4, 4.6, dark, 1.35);
  };

  FACES.bibi = (g, x, c, p, tint) => {
    const dark = "#231d16", y = c + 1.9, gold = TINT[tint] || "#ffd24a", wing = tint === "white" ? ACCENT.white : "#e8f7ff";
    // Still when it does nothing.
    const beat = p.extra ? sin(p.extraAt * TAU * 3) * p.extraOn : 0;
    for (const s of [-1, 1]) {
      const turn = s * (-0.32 + 0.35 * p.asleep + 0.18 * beat * (1 - p.asleep)), sn = sin(turn), cs = cos(turn);
      const dx = s * 6.2, dy = -1.2;
      g.fade(0.84, () => {
        g.c.fillStyle = wing;
        g.c.beginPath();
        g.c.ellipse(x + s * 12.2 + dx * cs - dy * sn, y - 1.5 + 1.8 * p.asleep + dx * sn + dy * cs, 6.4, 4, turn, 0, TAU);
        g.c.fill();
      });
      const tx = x + s * (7.2 + 1.2 * p.asleep) - p.look, ty = y - 11.8 - 0.6 * p.wide + 2.4 * p.asleep;
      g.c.strokeStyle = gold;
      g.c.lineWidth = 1.4;
      g.c.beginPath();
      g.c.moveTo(x + s * 4, y - 8.2);
      g.c.quadraticCurveTo(x + s * 4.8, y - 11.8, tx, ty);
      g.c.stroke();
      g.dot(tx, ty, 1.4, gold);
    }
    const mid = y + 0.4;
    g.c.save();
    g.c.beginPath();
    g.c.roundRect(x - 13, mid - 9.6, 26, 19.2, 9.6);
    g.c.clip();
    g.c.fillStyle = gold;
    g.c.fillRect(x - 13, mid - 9.6, 26, 19.2);
    g.c.fillStyle = dark;
    g.c.fillRect(x - 13, mid + 3.95, 26, 2.5);
    g.c.fillRect(x - 13, mid + 7.6, 26, 1.7);
    g.c.restore();
    const fx = x + p.look * 2, fy = y - 2 + p.lookY * 1.2;
    for (const s of [-1, 1]) {
      brow(g, p, fx + s * 5, fy - 4.2, s, dark, 0.62);
      bead(g, p, fx + s * 5, fy, s, 3.8, 4.6, dark);
    }
    blushes(g, p, fx, fy + 2.8, 8.2, 3.6, 2, warm(tint) ? "#d63a2b" : CORAL, 0.75);
    if (p.mouth > 0.05) mouth(g, p, fx, fy + 3.4, 2.8 + 1.8 * p.mouth, 1.6 + 2.8 * p.mouth, dark);
    else smile(g, p, fx, fy + 0.8, 3, dark, 1.25);
  };

  // ---------- what they wear ----------
  // From the middle of the face: the eyes, how far those move, half a lens, the
  // top of the head and the mouth.
  const frame = (kind, eye, turn, lens, top, mouth) => (FRAME[kind] = { eye, turn, lens, top, mouth });
  frame("bolitas", [12, -1], [0, 0], [7.2, 5.2], -9.4, 6.5);
  frame("michi", [9.8, 2.8], [0, 0], [6.4, 4.8], -8.4, 9);
  frame("pixel", [9, 0.8], [2.4, 1.6], [6.2, 4.6], -8, 7.5);
  frame("boo", [4.7, -2], [2.6, 1.8], [4.3, 3.4], -11.4, 3.4);
  frame("kero", [10.2, -2.8], [0, 0], [6.4, 4.8], -9, 5.7);
  frame("ollie", [6.2, 1.2], [2.1, 1.1], [5.6, 4.6], -7.4, 6.4);
  frame("nimbi", [5.8, 2.4], [2.4, 1.2], [5, 3.8], -9.8, 6.2);
  frame("spike", [5, 3.4], [1.8, 1], [4.5, 3.6], -10.6, 8.8);
  frame("pinchy", [6.6, -4.2], [1.4, 0], [5.4, 4], -8.4, 6);
  frame("bibi", [5, -0.1], [2, 1.2], [4.5, 3.6], -7.4, 3.3);

  WEAR.mask = (g, x, y0, p, kind) => {
    const f = FRAME[kind], wide = ["bolitas", "michi", "pixel", "kero"].includes(kind);
    const [w, h] = wide ? [34, 11.5] : [2 * (f.eye[0] + f.lens[0]) + 2, 8.5], y = y0 + f.eye[1];
    g.fade(0.7, () => g.line(x - w / 2 - 3, y, x + w / 2 + 3, y, PURPLE, 1.8));
    g.box(x, y, w + 1, h + 1, h / 2.2, "#c59aff");
    g.box(x, y, w - 1, h - 1, h / 2.5, "#6e38b8");
    g.icon("moon", x, y, 0.63 * h, GOLD);
  };
  WEAR.hat = (g, x, y, p, kind) => {
    const up = { michi: 2.9, pixel: 2.4 }[kind] ?? 0.2;
    g.placed(x + 2, y + FRAME[kind].top - up, 0.16, 0.87, () => {
      g.shape((q) => { q.moveTo(-7, 2); q.lineTo(0, -13); q.lineTo(7, 2); }, BLUE, "#fff", 0.8);
      g.line(-4, -3, 4, -3, GOLD, 1.6);
      g.dot(0, -13.5, 2.5, CORAL);
    });
  };
  WEAR.shades = (g, x0, y0, p, kind) => {
    const f = FRAME[kind], [w, h] = f.lens, x = x0 + p.look * f.turn[0], y = y0 + f.eye[1] + p.lookY * f.turn[1];
    const inner = f.eye[0] - w;
    g.line(x - inner - 0.6, y - 0.55 * h, x + inner + 0.6, y - 0.55 * h, "#f2f2f7", 1.6);
    for (const s of [-1, 1]) {
      const ex = x + s * f.eye[0];
      g.shape((q) => {
        q.moveTo(ex - w, y - 0.8 * h);
        q.lineTo(ex + w, y - 0.8 * h);
        q.quadraticCurveTo(ex + w, y + h, ex, y + h);
        q.quadraticCurveTo(ex - w, y + h, ex - w, y - 0.8 * h);
      }, "#17171a", "#f2f2f7", 1.1);
      g.fade(0.75, () => g.line(ex - 0.5 * w, y + 0.1 * h, ex - 0.1 * w, y - 0.45 * h, "#fff", 1.2));
    }
  };

  // ---------- what they use ----------
  const front = (draw) => (g, x, y, p, behind, f, high) => behind || draw(g, x, y, p, f, high);
  PROPS.pad = front((g, x, y, p) => {
    const [up, turn] = p.propAt;
    g.placed(x, y + 16 - up + p.bob, turn, 1, () => {
      g.box(0, 0, 25, 13, 6.5, "#000");
      g.box(0, 0, 24, 12, 6, "#6e707a");
      g.box(0, 0, 22, 10, 5, "#2f3036");
      g.line(-6.5, 0, -3.5, 0, "#fff", 1.6);
      g.line(-5, -1.5, -5, 1.5, "#fff", 1.6);
      g.dot(4.5, -1.5, 1.2, GREEN);
      g.dot(6.8, 0.5, 1.2, RED);
      g.dot(4.5, 2.2, 1.2, BLUE);
    });
  });
  PROPS.glow = (g, x, y, p, behind) => behind && g.glow(x, y, 50, "48 209 88", 0.62 * p.propAt[0]);
  PROPS.camera = front((g, x, y0, p) => {
    const [flash] = p.propAt, y = y0 + 9 + p.bob, shell = "#e5e5ea";
    g.box(x, y, 25.4, 16.4, 4.2, "#000");
    g.box(x, y - 6.9, 9, 5, 1.6, shell);
    g.box(x - 7.1, y - 6.9, 3.6, 3, 1, RED);
    g.box(x, y, 23, 14, 3.2, shell);
    g.box(x, y + 0.9, 23, 5, 0, "#8e8e93");
    g.dot(x, y, 5.6, shell);
    g.dot(x, y, 4.6, "#2c2c2e");
    g.dot(x, y, 2.7, BLUE);
    g.dot(x - 1.2, y - 1.3, 0.9, "#fff");
    g.box(x + 7.6, y - 4.2, 3.4, 2.4, 0.8, GOLD);
    g.glow(x, y, 90, "255 252 244", 0.9 * flash);
  });
  // A sheet that falls into its mouth.
  PROPS.sheet = front((g, x, y, p, f, high) => {
    const [at, size] = p.propAt;
    if (at >= 1) return;
    const from = -(high / 2 - p.rise) / p.grow - 11, w = 9 * size, h = 11 * size, cy = y + from + (f.mouth - from) * at;
    g.box(x, cy, w + 2.4, h + 2.4, 2.8, "#000");
    g.box(x, cy, w, h, 1.8 * size, ORANGE);
    for (let i = 0; i < 3; i++) g.line(x - 0.28 * w, cy + h * (0.22 * i - 0.22), x + (i === 2 ? 0.05 : 0.28) * w, cy + h * (0.22 * i - 0.22), "#fff3dc", size);
  });
  PROPS.alarm = front((g, x, y, p) => {
    const [swing, ring] = p.propAt;
    g.placed(x + 33, y, 0.16 * swing, 1, () => {
      for (const s of [-1, 1]) g.dot(s * 6.5, -7.2, 3.2, ORANGE);
      g.dot(0, 0, 8.8, "#000");
      g.dot(0, 0, 8.4, ORANGE);
      g.dot(0, 0, 6.8, "#fffffc");
      g.line(0, 0, 0, -4.2, "#1c1c1e", 1.5);
      g.line(0, 0, 3.2, 1.6, RED, 1.3);
      g.dot(0, 0, 1.1, "#1c1c1e");
      g.fade((ring - 0.1) * 3, () => {
        g.arc(11, -7, 3.5, 0.05, 0.25, ORANGE, 1.3);
        g.arc(-11, -7, 3.5, 0.7, 0.25, ORANGE, 1.3);
      });
    });
  });
  PROPS.wind = front((g, x, y, p) => {
    for (let i = 0; i < 3; i++) {
      const t = fract(p.propAt[0] + i / 3), wx = x - 38 + 18 * t, wy = y - 6 + 6 * i;
      g.fade(0.8 * arc(t), () => g.line(wx, wy, wx + 8, wy, ORANGE, 1.3));
    }
  });
  PROPS.coffee = front((g, x0, y, p) => {
    const x = x0 + 40, cup = WHITE;
    g.box(x, y + 2, 12, 10, 2.5, cup);
    g.arc(x + 6, y + 2, 2.8, 0.05, 0.45, cup, 1.6);
    g.box(x, y - 0.4, 9, 2.2, 1, "#8d5524");
    for (let i = 0; i < 2; i++) {
      const t = fract(p.propAt[0] + i / 2);
      g.fade(0.7 * arc(t), () => g.dot(x - 2.2 + 4.4 * i + 1.4 * sin(TAU * t), y - 4.5 - 6.5 * t, 1.3, "#fff"));
    }
  });
  PROPS.gift = front((g, x0, y0, p) => {
    const x = x0 + 34, y = y0 + 4 - p.propAt[0];
    g.box(x, y, 18, 15, 2.8, BLUE);
    g.box(x, y - 6.4, 20, 4.2, 1.8, "#389bff");
    g.box(x, y - 0.5, 3.6, 16, 0.5, GOLD);
    for (const s of [-1, 1]) g.arc(x + s * 2.6, y - 9.8, 2.4, 0, 1, GOLD, 1.4);
  });
  PROPS.confetti = (g, x, y, p, behind) => {
    const [t] = p.propAt, up = sin(PI * t);
    if (!behind) return;
    [[-36, CORAL], [-22, GOLD], [24, GREEN], [38, PURPLE]].forEach(([dx, color], i) =>
      g.fade(up, () => g.dot(x + dx * (0.5 + 0.7 * t), y - 4 - 16 * up + (i % 2 ? 5 : 0), 2, color)));
  };

  // ---------- the ten scenes ----------
  const act = (secs, pose) => ({ pose: (t) => pose(secs ? mod(t, secs) : t, t) });
  const awake = (t) => ({ ...AWAKE, open: steady(t) });
  Object.assign(MOMENTS, {
    // A controller connects: it drives, and is pleased with it.
    pad: act(4.4, (u, t) => {
      const drive = smooth((u - 0.2) / 0.25) * (1 - smooth((u - 2.8) / 0.2)), steer = sin((u - 0.2) * 8.5);
      return {
        ...awake(t), grow: 1.14, rise: -5, wide: 0.45 * drive, smile: smooth((u - 2.95) / 0.16) * (1 - smooth((u - 4.1) / 0.2)),
        look: 0.7 * drive * steer, tilt: 9 * drive * steer, bob: -1.2 * drive * abs(steer), prop: "pad", propAt: [4, 0.22 * drive * steer],
      };
    }),
    charge: act(2.4, (u) => {
      const jolt = arc((u - 0.2) / 0.46);
      return {
        ...HAPPY, grow: 1.24, stretch: 0.16 * jolt, bob: -2.5 * jolt, extra: "bolt", extraAt: 0.5, prop: "glow", propAt: [0.4 + 0.6 * jolt],
      };
    }),
    photo: act(3.4, (u) => {
      const aim = smooth((u - 0.25) / 0.16) * (1 - smooth((u - 1.35) / 0.14)), after = u - 1.3;
      const flash = after < 0 ? 0 : max(1 - after / 0.42, 0);
      return {
        ...AWAKE, grow: 1.12, rise: -3, wink: aim, lookY: 0.5 * aim, tilt: 4 * aim, bob: -1.2 * arc(after / 0.18),
        smile: smooth((after - 0.06) / 0.14) * (1 - smooth((u - 3) / 0.25)), prop: "camera", propAt: [flash],
      };
    }),
    eat: act(3.2, (u, t) => {
      const FALL = 0.6, v = clamp((u - 0.2) / FALL, 0, 1), after = u - 0.2 - FALL;
      const glad = smooth(after / 0.16) * (1 - smooth((u - 2.6) / 0.25));
      const [bob, stretch] = hops(after, 0.45, 3, 1), open = 1 - smooth(after / 0.16);
      return {
        ...awake(t), grow: 1.2, wide: 0.35 * smooth(v / 0.3) * open, mouth: smooth((v - 0.1) / 0.45) * open,
        lookY: smooth(v / 0.2) * (-1 + 1.4 * v * v) * open, bob, stretch: stretch + 0.06 * smooth(v / 0.6) * open, smile: glad,
        prop: "sheet", propAt: [after < 0 ? v * v : 1, 1 - 0.6 * smooth((v - 0.72) / 0.28)],
      };
    }),
    task: act(1.2, (u, t) => {
      const ring = arc(u / 0.42);
      return {
        ...awake(t), grow: 1.16, side: -11, wide: 0.35 * ring, look: 0.45, sway: 0.66 * ring * sin(t * 52),
        bob: -1.4 * ring * abs(sin(t * 18)), prop: "alarm", propAt: [ring * sin(t * 36), ring],
      };
    }),
    // The sound comes in gusts.
    loud: act(1.9, (u, t) => {
      const gust = 0.35 + 0.65 * arc(u / 1.5);
      return {
        ...AWAKE, grow: 1.16, open: 0.35, brow: -0.4, mouth: 0.45, tilt: 8 * gust,
        sway: 2.5 * gust + 0.8 * gust * sin(t * 52), prop: "wind", propAt: [t * 1.9],
      };
    }),
    mask: act(0, (t) => ({
      ...AWAKE, grow: 1.2, open: 0, asleep: 1, cheeks: 0.5, stretch: 0.05 * sin(t * 1.5), extra: "moon", extraAt: 0.5, wear: "mask",
    })),
    rest: act(0, (t) => ({
      ...HAPPY, grow: 1.16, side: -7, sway: 1.2 * sin(t * 2), stretch: 0.02 * sin(t * 2.2), prop: "coffee", propAt: [t * 0.5],
    })),
    gift: act(0, (t) => ({
      ...awake(t), grow: 1.16, side: -15, wide: 0.35, look: 0.85, tilt: 7, prop: "gift", propAt: [3.5 * abs(sin(t * 3.2))],
    })),
    party: act(3, (u) => {
      const [bob, stretch] = hops(u - 0.2, 0.42, 4.5, 2), t = clamp((u - 0.2) / 1.3, 0, 1);
      return { ...HAPPY, grow: 1.1, rise: 6, bob, stretch, extra: "star", extraAt: t, prop: "confetti", propAt: [t], wear: "hat" };
    }),
  });
  // How high the notch is for it.
  Brimsy.HIGH = 46;
})();
