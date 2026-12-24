// The music and the little sounds of the demo, made on the spot: no files, and
// nothing to load. Every part of the page has its own mix of the same tune.
(() => {
  "use strict";
  const BEAT = 60 / 104;
  const STEP = BEAT / 4;
  const LOUD = 1.2;
  // Four bars, and what is played in them. Notes are counted from middle C.
  const CHORDS = [[0, 4, 7, 11, 14], [-3, 0, 4, 7, 12], [-7, -3, 0, 4, 7], [-5, -1, 2, 4, 9]];
  const BASS = [-24, -27, -31, -29];
  const PLUCK = [0, null, 2, null, 4, null, 3, 1, null, 2, null, 3, 4, null, 2, null];
  const LEAD = [
    [0, 7, 3], [4, 9, 2], [6, 7, 2], [10, 4, 5],
    [16, 4, 3], [20, 7, 2], [22, 4, 2], [26, 2, 5],
    [32, 0, 3], [36, 4, 2], [38, 7, 2], [42, 9, 5],
    [48, 7, 3], [52, 11, 2], [54, 9, 2], [58, 7, 5],
  ];
  // How loud each voice is: plucks, bass, pad, drums, lead, clock.
  const MIX = {
    start: [0.8, 0, 0.6, 0, 0, 0],
    focus: [0.45, 0.6, 0.5, 0, 0, 0],
    water: [0.9, 0.7, 0.5, 0.35, 0, 0],
    shelf: [0.8, 0.9, 0.3, 0.8, 0, 0],
    music: [0.6, 1, 0.6, 1, 1, 0],
    code: [0.35, 1, 0.3, 0.8, 0, 0],
    team: [1, 1, 0.5, 0.9, 0, 0],
    battery: [0.5, 0.8, 0.7, 0.4, 0, 0],
    aside: [1, 1, 0.5, 0.9, 0, 0],
    yours: [1, 1, 0.6, 1, 0.5, 0],
    info: [0.5, 0.4, 0.6, 0, 0, 0],
    end: [0.25, 0, 0.8, 0, 0, 0],
  };
  const BACK = [1, 1, 0.6, 1, 0.6, 0];
  const hz = (n) => 261.63 * 2 ** (n / 12);

  class Tune {
    constructor() {
      const c = (this.c = new AudioContext());
      const node = (made, to) => (made.connect(to), made);
      const gain = (v, to) => {
        const g = node(c.createGain(), to);
        g.gain.value = v;
        return g;
      };
      const soft = node(c.createDynamicsCompressor(), c.destination);
      this.out = gain(LOUD, soft);
      this.fx = gain(0.8, this.out);
      this.band = gain(1, this.out);
      this.lid = node(c.createBiquadFilter(), this.band);
      this.lid.frequency.value = 9000;
      this.voices = MIX.start.map(() => gain(0, this.lid));
      // A short echo gives the plucks some room.
      const echo = c.createDelay(1);
      echo.delayTime.value = BEAT * 0.75;
      this.echo = echo;
      this.voices[0].connect(echo);
      echo.connect(gain(0.28, this.lid));
      echo.connect(gain(0.3, echo));
      const hiss = (this.hiss = c.createBuffer(1, c.sampleRate, c.sampleRate));
      const data = hiss.getChannelData(0);
      for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
      this.step = 0;
      this.at = c.currentTime + 0.1;
      this.timer = setInterval(() => this.ahead(), 40);
      this.scene("start");
    }

    // One note: from a pitch to a pitch, quick in and slow out.
    note(to, type, from, len, loud, at = this.c.currentTime, till = from) {
      const o = this.c.createOscillator();
      const g = this.c.createGain();
      o.type = type;
      o.frequency.setValueAtTime(from, at);
      if (till !== from) o.frequency.exponentialRampToValueAtTime(till, at + len);
      g.gain.setValueAtTime(0.0001, at);
      g.gain.exponentialRampToValueAtTime(loud, at + Math.min(0.008, len / 4));
      g.gain.exponentialRampToValueAtTime(0.0001, at + len);
      o.connect(g).connect(to);
      o.start(at);
      o.stop(at + len + 0.02);
    }
    noise(to, kind, from, till, len, loud, at = this.c.currentTime) {
      const s = this.c.createBufferSource();
      const f = this.c.createBiquadFilter();
      const g = this.c.createGain();
      s.buffer = this.hiss;
      f.type = kind;
      f.frequency.setValueAtTime(from, at);
      f.frequency.exponentialRampToValueAtTime(till, at + len);
      g.gain.setValueAtTime(loud, at);
      g.gain.exponentialRampToValueAtTime(0.0001, at + len);
      s.connect(f).connect(g).connect(to);
      s.start(at, Math.random() * 0.4, len + 0.02);
    }
    pad(chord, at) {
      for (const n of chord.slice(0, 4)) {
        const o = this.c.createOscillator();
        const g = this.c.createGain();
        o.type = "triangle";
        o.frequency.value = hz(n);
        g.gain.setValueAtTime(0, at);
        g.gain.linearRampToValueAtTime(0.045, at + BEAT);
        g.gain.setValueAtTime(0.045, at + BEAT * 3);
        g.gain.linearRampToValueAtTime(0, at + BEAT * 4.6);
        o.connect(g).connect(this.voices[2]);
        o.start(at);
        o.stop(at + BEAT * 4.7);
      }
    }

    ahead() {
      if (this.c.state !== "running" || this.rests()) return;
      // After a hiccup it goes on from now instead of catching up.
      if (this.at < this.c.currentTime - 0.1) this.at = this.c.currentTime + 0.05;
      while (this.at < this.c.currentTime + 0.18 && !this.rests()) {
        if (this.top && this.at > this.top - 0.01) this.step = this.top = 0;
        this.play(this.step, this.at + (this.step % 2 ? STEP * 0.16 : 0));
        this.step = (this.step + 1) % 64;
        this.at += STEP;
      }
    }
    // What is heard at this moment.
    now() {
      return this.c.currentTime - (this.c.outputLatency || 0);
    }
    // When the next bar starts (or with 4 steps, the next beat), but not within
    // `secs`.
    next(secs, steps = 16) {
      let { at, step } = this;
      while (step % steps || at < this.c.currentTime + secs) {
        step++;
        at += STEP;
      }
      return at;
    }
    // At that moment the tune starts from the top, or stops until `hold(false)`.
    restart(at) {
      this.top = at;
    }
    halt(at) {
      this.end = at;
    }
    rests() {
      return this.end && this.at > this.end - 0.01;
    }
    play(step, at) {
      const bar = step >> 4;
      const s = step % 16;
      const [pluck, bass, , drums, lead, clock] = this.voices;
      if (s === 0) this.pad(CHORDS[bar], at);
      if (PLUCK[s] !== null) {
        const f = hz(CHORDS[bar][PLUCK[s]] + 12);
        this.note(pluck, "sine", f, 0.42, 0.13, at);
        this.note(pluck, "sine", f * 4, 0.07, 0.035, at);
      }
      if (s === 0 || s === 6 || s === 10) this.note(bass, "triangle", hz(BASS[bar] + (s === 10 ? 12 : 0)), s ? 0.3 : 0.5, 0.3, at);
      if (s === 0 || s === 8) this.note(drums, "sine", 130, 0.16, 0.42, at, 45);
      if (s === 4 || s === 12) this.noise(drums, "bandpass", 1900, 1500, 0.11, 0.2, at);
      if (s % 4 === 2) this.noise(drums, "highpass", 7500, 8000, 0.04, 0.09, at);
      if (s % 4 === 0) this.note(clock, "square", s % 8 ? 900 : 1200, 0.03, 0.05, at);
      for (const [when, n, long] of LEAD) if (when === step) this.note(lead, "triangle", hz(n + 12), long * STEP * 1.5, 0.15, at);
    }

    glide(param, v, s) {
      param.cancelScheduledValues(this.c.currentTime);
      param.setTargetAtTime(v, this.c.currentTime, s);
    }
    scene(name) {
      if (!MIX[name] || name === this.name) return;
      this.name = name;
      MIX[name].forEach((v, i) => this.glide(this.voices[i].gain, v, 0.35));
      this.open(1);
    }
    // A lid on the music: 0 is closed, 1 is open.
    open(v) {
      this.glide(this.lid.frequency, 260 * 35 ** v, 0.12);
    }
    // The whole band again, after the battery ran down.
    back() {
      BACK.forEach((v, i) => this.glide(this.voices[i].gain, v, 0.08));
      this.glide(this.lid.frequency, 9100, 0.1);
    }
    hold(on) {
      this.glide(this.band.gain, on ? 0 : 1, on ? 0.03 : 0.005);
      if (on) return;
      this.end = 0;
      this.at = this.c.currentTime + 0.03;
      this.ahead();
    }
    // From 0 to 1, as the ear hears it.
    volume(v) {
      this.glide(this.out.gain, LOUD * v * v, 0.03);
    }
    tick(on) {
      this.glide(this.voices[5].gain, on ? 1 : 0, 0.02);
    }

    // ---------- the little sounds ----------
    click() {
      this.noise(this.fx, "bandpass", 2600, 1800, 0.035, 0.35);
    }
    boop(n = 0) {
      this.note(this.fx, "sine", hz(n + 12), 0.16, 0.2, undefined, hz(n + 19));
    }
    drop(n = 0) {
      this.note(this.fx, "sine", hz(n), 0.13, 0.32, undefined, hz(n + 16));
    }
    toss(n = 0) {
      this.noise(this.fx, "bandpass", 500, 3200, 0.28, 0.3);
      this.boop(n);
    }
    key() {
      this.noise(this.fx, "bandpass", 3000 + Math.random() * 1800, 2200, 0.022, 0.13);
    }
    worry() {
      const t = this.c.currentTime;
      [4, 0].forEach((n, i) => this.note(this.fx, "triangle", hz(n), 0.3, 0.2, t + i * 0.22));
    }
    charge() {
      this.note(this.fx, "sine", hz(-12), 0.9, 0.16, undefined, hz(12));
    }
    cheer() {
      const t = this.c.currentTime;
      [0, 4, 7, 12, 16].forEach((n, i) => this.note(this.fx, "triangle", hz(n + 12), 0.5, 0.14, t + i * 0.075));
    }
    // A soft voice that swells and dies away.
    swell(n, at, rise, len, loud) {
      const o = this.c.createOscillator();
      const g = this.c.createGain();
      o.frequency.value = hz(n);
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(loud, at + rise);
      g.gain.setTargetAtTime(0, at + rise, len / 5);
      o.connect(g).connect(this.band);
      o.start(at);
      o.stop(at + rise + len);
    }
    // The tune comes home: four plucks that slow down, up to a high C over a
    // warm chord that dies away by itself.
    last() {
      const t = this.next(0.2, 4);
      clearInterval(this.timer);
      this.voices.forEach((v) => this.glide(v.gain, 0, 0.12));
      const bell = (n, at, len, loud) => {
        for (const to of [this.band, this.echo]) this.note(to, "sine", hz(n), len, loud, at);
        this.note(this.band, "sine", hz(n + 24), len / 5, loud / 6, at);
      };
      const when = [0, 0.29, 0.6, 0.95];
      [7, 9, 12, 16].forEach((n, i) => bell(n, t + when[i], 0.9, 0.13));
      const home = t + 1.4;
      bell(24, home, 2.6, 0.15);
      [[-24, 0.2], [-12, 0.15], [-5, 0.09], [0, 0.08], [4, 0.07], [7, 0.05]].forEach(([n, loud], i) => this.swell(n, home + i * 0.02, 0.12, 2.8, loud));
    }
    stop() {
      if (this.gone) return;
      this.gone = true;
      clearInterval(this.timer);
      this.glide(this.out.gain, 0, 0.08);
      setTimeout(() => this.c.close(), 500);
    }
  }
  Tune.BEAT = BEAT;
  Brimsy.Tune = Tune;
})();
