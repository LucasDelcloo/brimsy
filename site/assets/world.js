// What fills the page behind the words. Each scene has a layer that grows from
// the bottom edge and sinks back into it, from wherever it is at that moment.
(() => {
  "use strict";
  const { sin, cos, abs, min, max, floor, PI, random, hypot } = Math;
  const TAU = 2 * PI;
  const clamp = (v, a, b) => min(max(v, a), b);
  const smooth = (t) => ((t = clamp(t, 0, 1)), t * t * (3 - 2 * t));
  // The same "random" number for the same place, every time.
  const seed = (n) => {
    const v = sin(n * 127.1 + 311.7) * 43758.5453;
    return v - floor(v);
  };
  const FUN = ["#ff8a3d", "#ffd24a", "#4fd582", "#5aaeff", "#b28dff", "#ff85bc"];

  // Goes to its goal and keeps its speed when the goal moves.
  class Spring {
    constructor(v = 0, stiff = 90, damp = 17) { Object.assign(this, { v, to: v, speed: 0, stiff, damp }); }
    step(dt) {
      for (let i = 0; i < 3; i++) {
        this.speed += ((this.to - this.v) * this.stiff - this.speed * this.damp) * (dt / 3);
        this.v += this.speed * (dt / 3);
      }
      return this.v;
    }
  }

  const LAYERS = {
    // A light on whoever is acting, with dust in it.
    plays(w, c, on, dt) {
      const { at = 0 } = w.data.plays ?? {};
      const turn = (w.beam ??= new Spring(0, 60, 9));
      if (w.act !== at) turn.speed += (at % 2 ? 1 : -1) * 0.5;
      w.act = at;
      turn.step(dt);
      const x = w.W / 2, half = min(w.W * 0.17, 200), foot = half * 1.9 + 30, lean = turn.v * w.H * 0.6;
      const beam = c.createLinearGradient(0, 0, 0, w.H);
      const soft = w.dark ? 0.17 : 0.62;
      beam.addColorStop(0, `rgb(255 255 255 / ${soft})`);
      beam.addColorStop(1, `rgb(255 255 255 / ${soft * 0.3})`);
      c.globalAlpha = on;
      c.fillStyle = beam;
      c.beginPath();
      c.moveTo(x - half, 0);
      c.lineTo(x + half, 0);
      c.lineTo(x + foot + lean, w.H);
      c.lineTo(x - foot + lean, w.H);
      c.fill();
      c.fillStyle = "#fff";
      for (let i = 0; i < 26; i++) {
        const fall = (seed(i) + w.t * (0.012 + 0.02 * seed(i + 30))) % 1, y = fall * w.H;
        const wide = half + (foot - half) * fall;
        c.globalAlpha = on * (w.dark ? 0.5 : 0.95) * smooth(fall * 5) * smooth((1 - fall) * 5);
        c.beginPath();
        c.arc(x + lean * fall + (2 * seed(i + 60) - 1) * wide * 0.9 + 12 * sin(w.t * 0.5 + i), y, 1.5 + 2.4 * seed(i + 90), 0, TAU);
        c.fill();
      }
      c.globalAlpha = 1;
    },

    // The time left, as a disc behind the digits.
    focus(w, c, on, dt) {
      const { x = w.W * 0.75, y = w.H * 0.6, left = 1 } = w.data.focus ?? {};
      const at = (w.pie ??= new Spring(1, 160, 22));
      at.to = left;
      at.step(dt);
      const r = min(w.W * 0.34, w.H * 0.36) * on;
      if (r < 1) return;
      c.fillStyle = w.dark ? "rgb(255 122 89 / .16)" : "rgb(255 122 89 / .28)";
      c.beginPath();
      c.arc(x, y, r, 0, TAU);
      c.fill();
      const beat = 1 + 0.012 * sin(w.t * TAU);
      c.fillStyle = w.dark ? "#a8402a" : "#ff8d6f";
      c.beginPath();
      c.moveTo(x, y);
      c.arc(x, y, r * 0.93 * beat, -PI / 2, -PI / 2 + TAU * clamp(at.v, 0, 1));
      c.fill();
    },

    // A page full of water. Stir it with the mouse.
    water(w, c, on, dt) {
      const { level = 0.25 } = w.data.water ?? {};
      const rise = (w.rise ??= new Spring(level, 60, 9));
      rise.to = level;
      rise.step(dt);
      const n = 72;
      const h = (w.wave ??= new Float32Array(n + 1)), v = (w.swell ??= new Float32Array(n + 1));
      for (let s = 0; s < 2; s++) {
        for (let i = 0; i <= n; i++) {
          const near = (h[max(i - 1, 0)] + h[min(i + 1, n)]) / 2 - h[i];
          v[i] = (v[i] + (near * 150 - h[i] * 9) * (dt / 2) * 4) * (1 - dt * 0.9);
        }
        for (let i = 0; i <= n; i++) h[i] += v[i] * (dt / 2);
      }
      const top = w.H * (1 - on * (0.14 + 0.66 * rise.v));
      w.surface = top;
      for (const [k, color] of [[1, w.dark ? "#1b5a8c" : "#8fcbff"], [0, w.dark ? "#1f6fae" : "#62b5fb"]]) {
        c.fillStyle = color;
        c.beginPath();
        c.moveTo(0, w.H);
        for (let i = 0; i <= n; i++) {
          const x = (i / n) * w.W;
          c.lineTo(x, top - k * 14 + h[i] * (1 - k * 0.4) + 7 * sin(x / 130 + w.t * (1.2 + k * 0.5) + k * 2) + 4 * sin(x / 61 - w.t * 1.7));
        }
        c.lineTo(w.W, w.H);
        c.fill();
      }
      c.strokeStyle = "rgb(255 255 255 / .55)";
      c.lineWidth = 2;
      for (let i = 0; i < 16; i++) {
        const up = (seed(i) + w.t * (0.05 + 0.06 * seed(i + 40))) % 1;
        const y = w.H - up * (w.H - top), r = 3 + 8 * seed(i + 80);
        c.globalAlpha = on * smooth((1 - up) * 6) * smooth(up * 6);
        c.beginPath();
        c.arc(seed(i + 9) * w.W + 9 * sin(w.t * 1.4 + i), y, r, 0, TAU);
        c.stroke();
      }
      c.globalAlpha = 1;
      // The drop that Michi lets fall.
      if (w.drop) {
        w.drop.v += 2600 * dt;
        w.drop.y += w.drop.v * dt;
        if (w.drop.y > top) {
          w.splash(w.drop.x, 900);
          w.drop = null;
        } else {
          c.fillStyle = w.dark ? "#4ab3ff" : "#3a9df0";
          c.beginPath();
          c.ellipse(w.drop.x, w.drop.y, 9, 13, 0, 0, TAU);
          c.fill();
        }
      }
    },

    // Bars that dance as long as the song plays, higher around the mouse.
    music(w, c, on, dt) {
      const { playing = true } = w.data.music ?? {};
      const loud = (w.loud ??= new Spring(1, 70, 14));
      loud.to = playing ? 1 : 0.06;
      loud.step(dt);
      const step = max(w.W / 44, 18), n = Math.ceil(w.W / step);
      c.fillStyle = w.dark ? "#8b2f68" : "#ff9acb";
      for (let i = 0; i < n; i++) {
        const beat = abs(sin(w.t * 4.5 + seed(i) * 0.9));
        const wob = 0.5 + 0.5 * sin(w.t * (2 + 3 * seed(i + 7)) + i * 1.3);
        const near = w.mouse ? Math.exp(-(((i + 0.5) * step - w.mouse.x) ** 2) / 14000) : 0;
        const tall = w.H * (0.03 + loud.v * (0.05 + 0.17 * beat * (0.4 + 0.6 * seed(i + 3)) + 0.1 * wob + 0.12 * near)) * on;
        c.beginPath();
        c.roundRect(i * step + step * 0.14, w.H - tall, step * 0.72, tall + 20, step * 0.36);
        c.fill();
      }
    },

    // The whole page is the battery.
    battery(w, c, on, dt) {
      const { level = 1, charging = false } = w.data.battery ?? {};
      const cell = (w.cell ??= new Spring(1, 120, 20));
      cell.to = level;
      cell.step(dt);
      const edge = w.W * clamp(cell.v, 0, 1.02) * on;
      const low = smooth((0.24 - cell.v) / 0.09);
      c.fillStyle = w.dark ? "#4d7a17" : "#b9e052";
      const shape = () => {
        c.beginPath();
        c.moveTo(0, 0);
        for (let y = 0; y <= w.H + 20; y += 20) c.lineTo(edge + 9 * sin(y / 70 + w.t * 2) + 5 * sin(y / 31 - w.t * 3), y);
        c.lineTo(0, w.H);
      };
      shape();
      c.fill();
      c.globalAlpha = low * (0.9 + 0.1 * sin(w.t * 6));
      c.fillStyle = w.dark ? "#b3362a" : "#ff7262";
      shape();
      c.fill();
      c.globalAlpha = 1;
      const flow = (w.flow ??= new Spring(0, 60, 14));
      flow.to = charging ? 1 : 0;
      flow.step(dt);
      if (flow.v > 0.02) {
        c.save();
        shape();
        c.clip();
        c.fillStyle = "rgb(255 255 255 / .22)";
        for (let x = -w.H + ((w.t * 260) % 120); x < edge + w.H; x += 120) {
          c.globalAlpha = clamp(flow.v, 0, 1);
          c.beginPath();
          c.moveTo(x, w.H);
          c.lineTo(x + w.H * 0.6, 0);
          c.lineTo(x + w.H * 0.6 + 46, 0);
          c.lineTo(x + 46, w.H);
          c.fill();
        }
        c.restore();
      }
    },

    // Lines of code that do what Pixel does.
    code(w, c, on, dt) {
      const { act = "think" } = w.data.code ?? {};
      const is = (w.acts ??= Object.fromEntries(["think", "read", "write", "run", "web"].map((a) => [a, new Spring(0, 130, 22)])));
      for (const a in is) {
        is[a].to = a === act ? 1 : 0;
        is[a].step(dt);
      }
      w.typed = (w.typed ?? 40) + dt * 2.6 * is.write.v;
      const row = 26, rows = Math.ceil((w.H * 0.42) / row), whole = floor(w.typed), part = w.typed - whole;
      const colors = w.dark ? ["#5fd98f", "#f6f3ee", "#8fc4ff", "#ffc46b"] : ["#1f8f4e", "#17151c", "#2467b8", "#b0640a"];
      const wide = min(w.W, 1500);
      for (let i = 0; i < rows; i++) {
        const line = whole - i, y = w.H - (i + 1) * row - part * row + (1 - on) * rows * row;
        const typing = i === 0;
        let x = w.W * 0.04 + 34 * floor(3 * seed(line + 0.5));
        let room = typing ? part * wide : Infinity;
        const sweep = Math.exp(-(((i - rows * (1 - ((w.t * 0.45) % 1))) / 1.1) ** 2)) * is.read.v;
        const calm = 0.16 * (1 - i / rows) + 0.03 + 0.1 * is.think.v * sin(w.t * 2.4 - i * 0.5) ** 2 * (1 - i / rows);
        const count = 2 + floor(4 * seed(line * 3.3));
        for (let j = 0; j < count && room > 0; j++) {
          const len = min(wide * (0.03 + 0.13 * seed(line * 7 + j)), room);
          const lens = is.web.v * Math.exp(-(hypot(x + len / 2 - w.W * (0.5 + 0.42 * sin(w.t * 1.1)), y - w.H * 0.82) ** 2) / 26000);
          c.globalAlpha = clamp(calm + 0.4 * sweep + 0.55 * lens, 0, 0.8);
          c.fillStyle = colors[floor(4 * seed(line * 11 + j * 5))];
          c.beginPath();
          c.roundRect(x, y - 5 * lens, max(len, 4), 11 + 9 * lens, 6);
          c.fill();
          x += len + 14;
          room -= len + 14;
        }
        if (typing && is.write.v > 0.05) {
          c.globalAlpha = is.write.v;
          c.fillStyle = "#ff9f0a";
          c.fillRect(x, y - 4, 4, 20);
        }
        // Tests that pass, one after the other.
        const tick = clamp((w.t * 5) % (rows + 6) - i, 0, 1) * is.run.v;
        if (tick > 0.01) {
          c.globalAlpha = tick * (1 - 0.6 * (i / rows));
          c.strokeStyle = w.dark ? "#5fe394" : "#17803f";
          c.lineWidth = 4;
          c.beginPath();
          c.moveTo(w.W * 0.96 - 16, y + 5);
          c.lineTo(w.W * 0.96 - 9, y + 12);
          c.lineTo(w.W * 0.96 + 5 * tick, y + 12 - 16 * tick);
          c.stroke();
        }
      }
      c.globalAlpha = 1;
    },

    // Everyone's work passes by on their own track; who waits, stands still.
    team(w, c, on, dt) {
      const { lanes = [] } = w.data.team ?? {};
      const state = (w.lanes ??= [0, 1, 2, 3].map(() => ({ on: new Spring(0, 90, 17), run: new Spring(1, 50, 13), at: 0 })));
      const high = w.W < 760 ? 14 : clamp(w.H * 0.032, 16, 34), gap = high * 0.36;
      state.forEach((s, i) => {
        const lane = lanes[i];
        s.on.to = lane ? 1 : 0;
        s.run.to = lane?.waits ? 0 : 1;
        s.on.step(dt);
        s.run.step(dt);
        s.at += dt * (90 + 34 * i) * s.run.v;
        const y = w.H - (4 - i) * (high + gap) - gap + (1 - on * s.on.v) * (w.H * 0.3);
        c.fillStyle = w.dark ? "rgb(255 255 255 / .06)" : "rgb(23 21 28 / .06)";
        c.fillRect(0, y, w.W, high);
        c.fillStyle = ["#ff8a3d", "#f5f5f5", "#5aaeff", "#9a6dff"][i];
        const first = floor(s.at / 170);
        for (let j = -1; j < w.W / 170 + 1; j++) {
          const n = j - first, len = 46 + 96 * seed(n * 3 + i * 17);
          const shake = lane?.waits ? 2.5 * sin(w.t * 22) * smooth(sin(w.t * 2.2) * 3 - 1.6) : 0;
          c.beginPath();
          c.roundRect(j * 170 + (s.at % 170) + shake, y + 4, len, high - 8, (high - 8) / 2.6);
          c.fill();
        }
      });
    },

    // Your windows. Without the bar, they have the whole screen.
    taskbar(w, c, on, dt) {
      const { free = false } = w.data.taskbar ?? {};
      const room = (w.free ??= new Spring(0, 80, 13));
      room.to = free ? 1 : 0;
      room.step(dt);
      const bar = w.W < 760 ? 118 : 62, low = w.H - (bar + 14) * (1 - room.v) - 14 * room.v;
      const down = (1 - on) * w.H, gap = min(w.W * 0.02, 22);
      const pane = (x, y, wide, lines) => {
        const high = low - y;
        c.fillStyle = w.dark ? "rgb(255 255 255 / .07)" : "rgb(255 255 255 / .42)";
        c.beginPath();
        c.roundRect(x, y + down, wide, high, 18);
        c.fill();
        c.fillStyle = w.dark ? "rgb(255 255 255 / .07)" : "rgb(70 88 190 / .1)";
        for (let i = 0; i < lines && y + 96 + i * 34 < low; i++) {
          c.beginPath();
          c.roundRect(x + 26, y + 70 + i * 34 + down, (wide - 52) * (0.35 + 0.6 * seed(i + wide)), 12, 6);
          c.fill();
        }
      };
      const y = w.H * 0.34;
      pane(gap, y, w.W * 0.62 - gap * 1.5, 0);
      pane(w.W * 0.62 + gap * 0.5, y, w.W * 0.38 - gap * 1.5, 0);
    },

    // The window that the notch is in front of.
    aside(w, c, on, dt) {
      const { tab = 0 } = w.data.aside ?? {};
      const bits = (w.bits ??= Array.from({ length: 11 }, () => ({ x: new Spring(0, 90, 15), y: new Spring(0, 90, 15), w: new Spring(0.2, 90, 15), h: new Spring(20, 90, 15) })));
      c.fillStyle = w.dark ? "rgb(255 255 255 / .09)" : "rgb(9 80 78 / .13)";
      bits.forEach((b, i) => {
        const s = (k) => seed(i * 5 + k + tab * 71);
        const big = i < 3;
        b.x.to = big ? 0.04 + 0.32 * i : 0.04 + 0.48 * (i % 2);
        b.y.to = big ? 0.8 : w.W < 760 ? 0.17 + 0.045 * floor((i - 3) / 2) : 0.22 + 0.05 * floor((i - 3) / 2);
        b.w.to = big ? 0.28 : 0.18 + 0.24 * s(1);
        b.h.to = big ? w.H * (0.12 + 0.2 * s(2)) : w.W < 760 ? 9 : 14;
        for (const k of ["x", "y", "w", "h"]) b[k].step(dt);
        c.beginPath();
        c.roundRect(b.x.v * w.W, b.y.v * w.H + (1 - on) * w.H * 0.7, max(b.w.v, 0.02) * w.W, max(b.h.v, 4), big ? 22 : 7);
        c.fill();
      });
    },

    // Balloons in the colour you chose. They get out of the mouse's way.
    yours(w, c, on, dt) {
      const { color = "#f5f5f5" } = w.data.yours ?? {};
      const n = w.W < 760 ? 9 : 16;
      const all = (w.balls ??= Array.from({ length: 16 }, () => ({ dx: 0, dy: 0, vx: 0, vy: 0 })));
      c.fillStyle = color;
      for (let i = 0; i < n; i++) {
        const b = all[i], r = min(w.W, w.H) * (0.03 + 0.085 * seed(i + 2));
        const x = w.W * seed(i * 3 + 1) + 26 * sin(w.t * 0.5 + i * 2), y = w.H * (0.32 + 0.66 * seed(i * 7 + 4)) + 20 * cos(w.t * 0.6 + i);
        if (w.mouse) {
          const ax = x + b.dx - w.mouse.x, ay = y + b.dy - w.mouse.y, d = hypot(ax, ay) || 1;
          const push = max(0, 1 - d / (r + 130)) * 2600 * dt;
          b.vx += (ax / d) * push;
          b.vy += (ay / d) * push;
        }
        b.vx += (-b.dx * 26 - b.vx * 4) * dt;
        b.vy += (-b.dy * 26 - b.vy * 4) * dt;
        b.dx += b.vx * dt;
        b.dy += b.vy * dt;
        c.globalAlpha = w.dark ? 0.3 : 0.5;
        c.beginPath();
        c.arc(x + b.dx, y + b.dy + (1 - on) * w.H, r, 0, TAU);
        c.fill();
      }
      c.globalAlpha = 1;
    },

    // Night falls over the end.
    end(w, c, on) {
      const px = w.mouse ? (w.mouse.x / w.W - 0.5) * 14 : 0;
      c.fillStyle = "#fff";
      for (let i = 0; i < 70; i++) {
        const deep = 0.4 + seed(i + 5), glow = 0.35 + 0.65 * sin(w.t * (0.6 + seed(i)) + i) ** 2;
        c.globalAlpha = on * glow * (w.dark ? 0.8 : 0.9);
        c.beginPath();
        c.arc(seed(i * 2 + 1) * w.W - px * deep, seed(i * 3 + 2) * w.H * 0.95, 0.9 + 1.7 * seed(i + 90), 0, TAU);
        c.fill();
      }
      c.globalAlpha = 1;
      const r = min(w.W, w.H) * 0.12, x = w.W * 0.86 - px * 2, y = w.H * (1.25 - 0.94 * on);
      c.fillStyle = "#fff3c9";
      c.beginPath();
      c.arc(x, y, r, 0.35 * PI, 1.65 * PI);
      c.bezierCurveTo(x - r * 0.35, y - r * 0.55, x - r * 0.35, y + r * 0.55, x + r * cos(0.35 * PI), y + r * sin(0.35 * PI));
      c.fill();
    },
  };

  class World {
    constructor(canvas, copy, still) {
      this.canvas = canvas;
      this.c = canvas.getContext("2d");
      this.copy = copy;
      this.c2 = copy.getContext("2d");
      this.still = still;
      this.t = 0;
      this.data = {};
      this.mouse = null;
      this.bits2 = [];
      this.on = Object.fromEntries(Object.keys(LAYERS).map((k) => [k, new Spring(0, 60, 14.5)]));
      this.scene = "";
      this.resize();
      addEventListener("resize", () => this.resize());
      let last = 0;
      const frame = (ms) => {
        const dt = clamp((ms - last) / 1000, 0, 0.033);
        last = ms;
        this.frame(dt);
        requestAnimationFrame(frame);
      };
      requestAnimationFrame(frame);
    }
    resize() {
      const dpr = min(devicePixelRatio || 1, 1.5);
      const top = parseFloat(getComputedStyle(this.copy).height) || 0;
      [this.W, this.H, this.dpr] = [this.canvas.clientWidth, this.canvas.clientHeight, dpr];
      this.canvas.width = Math.round(this.W * dpr);
      this.canvas.height = Math.round(this.H * dpr);
      this.copy.width = this.canvas.width;
      this.copy.height = Math.round(top * dpr);
      this.dirty = true;
    }
    show(scene, data) {
      if (data) this.data[scene] = data;
      if (scene !== this.scene) for (const k in this.on) this.on[k].to = k === scene ? 1 : 0;
      this.scene = scene;
      this.dirty = true;
    }
    // Something heavy falls into the water at x.
    splash(x, force) {
      if (!this.swell || this.still) return;
      const n = this.swell.length - 1, at = (x / this.W) * n;
      for (let i = 0; i <= n; i++) this.swell[i] += force * Math.exp(-((i - at) ** 2) / 5);
    }
    drip(x, y) {
      if (!this.still) this.drop = { x, y, v: 0 };
    }
    cheer(x, y, n = 36) {
      if (this.still) return;
      for (let i = 0; i < n; i++) {
        const a = random() * TAU, f = 160 + 520 * random();
        this.bits2.push({ x, y, vx: cos(a) * f, vy: sin(a) * f * 0.8 - 80, a: random() * TAU, va: 12 * (random() - 0.5), life: 1.5 + 0.7 * random(), color: FUN[i % FUN.length] });
      }
    }
    move(x, y) {
      const was = this.mouse;
      this.mouse = { x, y };
      if (was && this.scene === "water" && this.surface && abs(y - this.surface) < 90) this.splash(x, clamp((y - was.y) * 9 + abs(x - was.x) * 2.5, -160, 160));
    }
    frame(dt) {
      if (this.still) {
        if (!this.dirty) return;
        for (const s of Object.values(this.on)) [s.v, s.speed] = [s.to, 0];
        dt = 0.033;
      } else this.t += dt;
      const { c } = this, awake = [];
      for (const k in this.on) {
        const s = this.on[k];
        s.step(this.still ? 0 : dt);
        if (s.v > 0.004 || s.to) awake.push(k);
      }
      const busy = awake.length > 0 || this.bits2.length > 0;
      if (!busy && this.empty) return;
      this.empty = !busy;
      this.dirty = false;
      c.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
      c.clearRect(0, 0, this.W, this.H);
      c.lineCap = c.lineJoin = "round";
      for (const k of awake) {
        // Without movement the springs inside are simply there.
        for (let i = this.still ? 60 : 1; i > 1; i--) LAYERS[k](this, c, 1, dt);
        if (this.still) c.clearRect(0, 0, this.W, this.H);
        LAYERS[k](this, c, max(this.on[k].v, 0), dt);
      }
      this.bits2 = this.bits2.filter((b) => (b.life -= dt) > 0);
      for (const b of this.bits2) {
        b.vy += 900 * dt;
        b.vx *= 1 - 1.4 * dt;
        b.x += b.vx * dt;
        b.y += b.vy * dt;
        b.a += b.va * dt;
        c.save();
        c.translate(b.x, b.y);
        c.rotate(b.a);
        c.globalAlpha = min(b.life * 2, 1);
        c.fillStyle = b.color;
        c.beginPath();
        c.roundRect(-7, -4, 14, 8, 3);
        c.fill();
        c.restore();
      }
      // The strip that hides words under the notch shows the same world.
      this.c2.clearRect(0, 0, this.copy.width, this.copy.height);
      if (this.copy.height) this.c2.drawImage(this.canvas, 0, 0, this.copy.width, this.copy.height, 0, 0, this.copy.width, this.copy.height);
    }
  }

  Object.assign(window.Brimsy, { World, Spring });
})();
