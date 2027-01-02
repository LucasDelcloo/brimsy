// The notch of the first page: it opens, it has pages you can really use, and
// whoever lives in it joins in. Nothing of it leaves the page you are on.
(() => {
  "use strict";
  const { Stage, TINT, HIGH } = Brimsy;
  // The words of this page's language: English is written here, the others come with the page.
  const WORDS = window.brimsyWords || {}, lang = document.documentElement.lang;
  const t = (en, ...v) => v.reduce((s, x) => s.replace("{}", () => x), WORDS[en] || en);
  const number = (n, d) => n.toLocaleString(lang, { minimumFractionDigits: d, maximumFractionDigits: d });
  const $ = (q, from = document) => from.querySelector(q);
  const all = (q, from = document) => [...from.querySelectorAll(q)];
  const clamp = (v, a, b) => Math.min(Math.max(v, a), b);
  const ic = (name) => `<svg class="ic" aria-hidden="true"><use href="#a-${name}"/></svg>`;
  const use = (el, name) => $("use", el).setAttribute("href", `#a-${name}`);
  const pressed = (el, on) => el.setAttribute("aria-pressed", String(on));
  const two = (n) => String(n).padStart(2, "0");
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const phone = matchMedia("(max-width: 760px)");

  const notch = $("#notch"), face = $("#face"), hero = $("#hero"), say = $(".say"), lead = $("#lead"), dock = $("#dock"), chooser = $("#chooser"), flood = $(".flood");
  const pages = all(".page"), names = pages.map((p) => p.dataset.page), leaves = names.filter((n) => n !== "taskbar"), panels = ["net", "sound", "notes"];
  const views = [...names, "mascots"];
  const page = (name) => pages[names.indexOf(name)];
  const INVITE = $("#invite").textContent;
  const SAYS = {
    "": lead.textContent,
    music: t("Music and video from any player in Windows, with the lyrics in time. Close the notch and your mascot dances along."),
    focus: t("A Pomodoro, a loose timer or a stopwatch. Close the notch and your mascot gets to work with you."),
    water: t("A daily goal and one click per glass. Your mascot takes a sip too, once the notch closes."),
    shelf: t("Drop files here and drag them out anywhere. Try it with one of your own, it stays in this page. None at hand?"),
    tasks: t("Tasks with times, notes and repeats, next to your calendars. Tick one off."),
    ai: t("Claude Code, Codex and seven others. Each gets a mascot that shows what it is doing, and tells you when it is done."),
    taskbar: t("Everything beside the clock opens in the notch, and Windows can hide its own bar."),
    mascots: t("Ten characters in eight colours. They react to what happens on your PC, or stay quiet if you like that better."),
  };

  // ---------- who lives in it ----------
  const me = { kind: "pixel", tint: "orange" };
  const pill = (canvas, still, more) => new Stage(canvas, { still, shape: "pill", wide: 150, bare: true, ...more });
  const stage = pill($("canvas", face), calm.matches);
  const state = { at: "", last: "music", down: false, since: 0, asleep: false, dragging: false, wide: false, panel: "sound", soon: null };
  const song = { n: 0, at: 62, on: false, seen: false };
  const timer = { left: 929, whole: 1500, on: false, rest: false, seen: false };
  const loose = { clock: "focus", min: 5, left: 300, on: false, free: true, since: 0, run: 0, going: false };
  const net = { wifi: true, blue: true, quiet: false, volume: 60, muted: false, mic: 70, joined: 0, joining: -1, devices: false, out: 0, choosing: false };
  const apps = [[t("Music"), "--coral", 80], [t("Video call"), "--mint", 60]];

  const STEPS = [["think", t("Thinking")], ["read", t("Reading")], ["write", t("Writing")], ["run", t("Running")], ["web", t("Searching")]];
  // In the app the mascot lives in the closed notch, so that is where it shows
  // how things stand: what plays, whether you are working, whether you want peace.
  const moment = () => {
    if (state.asleep) return "asleep";
    if (net.quiet) return "mask";
    if (timer.on) return timer.rest ? "rest" : "focus";
    if (song.on) return "music";
    return net.wifi ? "idle" : "worried";
  };
  const act = () => stage.cast([{ id: me.kind, kind: me.kind, tint: me.tint || null, moment: moment() }]);
  // What it has to say waits until the notch is closed.
  let tall = 0;
  const burst = (name, secs) => {
    if (notch.classList.contains("open")) return (state.soon = name);
    act();
    clearTimeout(tall);
    stage.tall(HIGH);
    notch.classList.add("tall");
    size();
    stage.burst(stage.actors.at(-1)?.id, name, secs);
    tall = setTimeout(() => {
      notch.classList.remove("tall");
      stage.tall(Brimsy.H);
      size();
    }, 2600);
  };

  // ---------- open and closed ----------
  const top = $(".top"), sides = () => (innerWidth <= 760 ? 0 : Math.max($("nav", top).offsetWidth, $(".brand", top).offsetWidth) + 34);
  const size = () => {
    const open = notch.classList.contains("open"), set = (k, v) => notch.style.setProperty(k, v);
    const shut = phone.matches ? 1.4 : 2.6, bar = state.at === "taskbar", wide = open && state.wide && state.at === "music";
    let [w, h, r, s] = notch.classList.contains("tall") ? [150, 46, 19, 13] : [150, 30, 14, 10], u = state.down ? 1 : shut;
    chooser.style.setProperty("--shut", `${30 * shut}px`);
    const text = say.offsetTop + lead.offsetTop;
    if (open) {
      [w, h, r, s] = [wide ? 520 : 420, 140, 32, 22];
      if (bar) h = 44 + $(".panel:not([hidden])").offsetHeight;
      u = Math.min(!state.down ? 1.6 : bar ? 1 : 1.2, phone.matches ? innerWidth / w : (innerWidth - 2 * sides()) / (w + 2 * s));
      // A tall panel leaves room for the words and the bar below it.
      if (bar && !state.down) u = Math.min(u, Math.max(0.85, ($("#invite").offsetTop - (say.offsetHeight - lead.offsetTop) - 24) / h));
      set("--k", u); set("--dh", `${h}px`);
    }
    set("--u", u); set("--w", `${Math.round(w * u / 2) * 2}px`); set("--h", `${h * u}px`); set("--r", `${r * u}px`); set("--s", `${s * u}px`);
    const low = state.at === "mascots" ? chooser.offsetTop + chooser.offsetHeight : h * u, covered = state.at !== "" && low + 12 > say.offsetTop;
    document.body.classList.toggle("covered", covered);
    hero.style.setProperty("--down", `${covered ? Math.max(0, low + 20 - text) : 0}px`);
  };
  const tone = (at) => (at === "" ? "var(--start)" : at === "mascots" && me.tint && me.tint !== "white" ? `color-mix(in srgb, ${TINT[me.tint]} 42%, var(--paper))` : `var(--${at})`);
  // The colour pours out of the notch over the one that was there.
  let pour = null;
  const paint = () => {
    const next = tone(state.at);
    if (next === hero.dataset.tone) return;
    pour?.finish();
    hero.dataset.tone = next;
    const done = () => {
      for (const el of [hero, chooser]) el.style.setProperty("--tone", next);
      flood.style.visibility = "";
      pour = null;
    };
    if (calm.matches || state.down) return done();
    flood.style.background = next;
    flood.style.visibility = "visible";
    pour = flood.animate({ clipPath: ["circle(0 at 50% 0)", "circle(125vmax at 50% 0)"] }, { duration: 760, easing: "cubic-bezier(0.45, 0, 0.3, 1)" });
    pour.onfinish = done;
  };
  const tell = (at) => {
    if (lead.dataset.at === at) return;
    lead.dataset.at = at;
    lead.textContent = SAYS[at];
    if (at === "shelf") {
      const b = document.createElement("button");
      b.type = "button";
      b.textContent = t("Toss one up");
      b.addEventListener("click", toss);
      lead.append(" ", b);
    }
    lead.animate({ opacity: [0, 1] }, { duration: 260, easing: "ease-out" });
  };
  const show = (at) => {
    if (at === state.at) return;
    const open = names.includes(at), was = notch.classList.contains("open");
    if (leaves.includes(at)) state.last = at;
    if (open && !was) clearTimeout(tall), notch.classList.remove("tall"), stage.tall(Brimsy.H);
    state.at = at;
    state.since = scrollY;
    state.asleep = false;
    const i = names.indexOf(open ? at : state.last);
    pages.forEach((p, n) => {
      p.classList.toggle("on", n === i);
      p.classList.toggle("past", n < i);
      p.inert = !open || n !== i;
    });
    notch.classList.toggle("open", open);
    notch.classList.toggle("bar-row", at === "taskbar" || (!open && notch.classList.contains("bar-row")));
    notch.classList.toggle("wide", state.wide && at === "music");
    document.body.classList.toggle("opened", at !== "");
    chooser.hidden = at !== "mascots";
    $("#dp").inert = !open;
    face.inert = open;
    face.setAttribute("aria-label", at === "mascots" ? t("Pet the mascot") : t("Open the notch"));
    all("#dots i").forEach((d, n) => d.classList.toggle("on", n === leaves.indexOf(state.last)));
    const shown = all("[data-open]", dock);
    for (const b of shown) pressed(b, b.dataset.open === at);
    const here = shown.findIndex((b) => b.dataset.open === at);
    if (here >= 0) $(".mark").style.setProperty("--i", here);
    if (here >= 0 && phone.matches) {
      const b = shown[here];
      dock.scrollTo({ left: b.offsetLeft - (dock.clientWidth - b.offsetWidth) / 2, behavior: calm.matches ? "auto" : "smooth" });
    }
    if (at === "focus" && !timer.seen) timer.seen = timer.on = true;
    if (at === "music" && !song.seen) song.seen = song.on = true;
    if (at === "mascots") cast();
    for (const h of helpers) h.stage.rest(at !== "ai");
    stage.rest(open);
    clocks();
    music();
    tell(at);
    $("#invite").textContent = at ? t("Click it again to close the notch.") : INVITE;
    size();
    paint();
    act();
    if (!open && state.soon) {
      const name = state.soon;
      state.soon = null;
      setTimeout(() => state.at !== at || burst(name), calm.matches ? 0 : 420);
    }
  };
  // Sideways: the next page, or beside each other the panels of the row.
  const step = (way) => {
    const next = (list, now) => list[(list.indexOf(now) + way + list.length) % list.length];
    state.at === "taskbar" ? panel(next(panels, state.panel)) : show(next(leaves, state.at));
  };

  $("#dots").innerHTML = leaves.map(() => "<i></i>").join("");
  for (const b of all("[data-open]")) {
    if (b.closest("#dock")) pressed(b, false);
    b.addEventListener("click", (e) => {
      state.from = b;
      show(b.closest("#dock") && state.at === b.dataset.open ? "" : b.dataset.open);
      // Opened with the keyboard, the choice is the next thing under it.
      if (!e.detail && state.at === "mascots") $("[aria-pressed=true]", chooser)?.focus({ preventScroll: true });
    });
  }
  $(".prev").addEventListener("click", () => step(-1));
  $(".next").addEventListener("click", () => step(1));
  $("#up").addEventListener("click", () => show(state.last));
  face.addEventListener("click", (e) => {
    if (state.at !== "mascots") return show(state.last);
    state.asleep = false;
    act();
    stage.pet(e.detail ? e.clientX : null);
  });
  // Sideways with a finger, as in the app with two.
  let from = null;
  notch.addEventListener("pointerdown", (e) => (from = notch.classList.contains("open") && !e.target.closest("input, #files") ? e.clientX : null));
  addEventListener("pointerup", (e) => {
    if (from !== null && Math.abs(e.clientX - from) > 48) step(e.clientX < from ? 1 : -1);
    from = null;
  });
  addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !state.at) return;
    // The keyboard goes back to the button that opened it, not to the top of the page.
    if (notch.contains(document.activeElement) || chooser.contains(document.activeElement)) (state.from || face).focus({ preventScroll: true });
    show("");
  });
  document.addEventListener("click", (e) => {
    if (state.down && state.at && !notch.contains(e.target) && !chooser.contains(e.target) && !e.target.closest("[data-open]")) show("");
  });
  // Read on and it makes room.
  addEventListener("scroll", () => {
    if (state.at && Math.abs(scrollY - state.since) > 140) show("");
  }, { passive: true });
  new IntersectionObserver((e) => {
    state.down = !e.at(-1).isIntersecting;
    document.body.classList.toggle("reading", state.down);
    size();
  }, { rootMargin: "-150px 0px 0px 0px" }).observe($(".say"));
  addEventListener("resize", size);

  // ---------- music ----------
  const SONGS = [
    { name: "Paper Lanterns", by: "The Example Band", long: 214, c: ["#6f3f9c", "#ff8f52", "#d2525f", "#7b2f6b", "#47204f"], tint: "#e98862", words: ["Every window holds a colour", "Every evening brings you near", "Count the lights along the harbour", "Drifting slowly past the pier"] },
    { name: "Slow Tuesday", by: "Nora Example", long: 187, c: ["#0f6a78", "#7fd6c2", "#3fa39c", "#1d6f78", "#0b4450"], tint: "#63d3bd", words: ["Kettle on and nowhere to be", "Rain is keeping time for me", "Half the day is still asleep"] },
    { name: "Window Seat", by: "Test Pattern", long: 241, c: ["#233a86", "#8db4ff", "#5f86d8", "#34549f", "#1a2a63"], tint: "#86adff", words: ["Fields go by like turning pages", "I have been here all along", "Save a seat for me tonight"] },
  ];
  const LINE = 5, words = $("#lyrics");
  const time = (s) => `${Math.floor(s / 60)}:${two(s % 60)}`;
  const music = () => {
    const s = SONGS[song.n], el = page("music"), track = $("#track");
    if (el.dataset.song !== String(song.n)) {
      el.dataset.song = song.n;
      $("#song").textContent = s.name;
      $("#artist").textContent = s.by;
      s.c.forEach((c, i) => el.style.setProperty(`--c${i + 1}`, c));
      el.style.setProperty("--tint", s.tint);
      track.max = s.long;
      words.replaceChildren(...Array.from({ length: Math.ceil(s.long / LINE) }, (_, i) => {
        const b = document.createElement("button");
        b.type = "button";
        b.textContent = s.words[i % s.words.length];
        b.addEventListener("click", () => { song.at = i * LINE; music(); });
        return b;
      }));
    }
    track.value = song.at;
    track.style.setProperty("--at", song.at / s.long);
    track.setAttribute("aria-valuetext", time(song.at));
    $("#gone").textContent = time(song.at);
    $("#left").textContent = `-${time(s.long - song.at)}`;
    const play = $("#play");
    use(play, song.on ? "pause" : "play");
    play.setAttribute("aria-label", song.on ? t("Pause") : t("Play"));
    el.classList.toggle("paused", !song.on);
    if (!state.wide) return;
    const i = Math.min(Math.floor(song.at / LINE), words.children.length - 1), now = words.children[i];
    [...words.children].forEach((b, n) => {
      b.className = n === i ? "now" : Math.abs(n - i) === 1 ? "near" : "";
      b.tabIndex = Math.abs(n - i) < 3 ? 0 : -1;
    });
    words.style.transform = `translateY(${54 - now.offsetTop - now.offsetHeight / 2}px)`;
  };
  const skip = (way) => {
    Object.assign(song, { n: (song.n + way + SONGS.length) % SONGS.length, at: 0, on: true });
    music();
  };
  $("#before").addEventListener("click", () => skip(-1));
  $("#after").addEventListener("click", () => skip(1));
  $("#play").addEventListener("click", () => {
    song.on = !song.on;
    music();
  });
  $("#track").addEventListener("input", (e) => {
    song.at = Math.min(+e.target.value, SONGS[song.n].long - 1);
    music();
  });
  $("#words").addEventListener("click", (e) => {
    state.wide = !state.wide;
    pressed(e.currentTarget, state.wide);
    notch.classList.toggle("wide", state.wide);
    size();
    music();
  });
  $("#mute").addEventListener("click", () => {
    net.muted = !net.muted;
    louder();
  });

  // ---------- focus, a timer and a stopwatch ----------
  const RING = 100, fp = page("focus");
  const ran = () => loose.run + (loose.going ? (performance.now() - loose.since) / 1000 : 0);
  let tenths = 0;
  const clocks = () => {
    const which = loose.clock, span = $("#clock span"), tail = $("#clock em"), secs = (s) => `${two(Math.floor(s / 60))}:${two(Math.floor(s) % 60)}`;
    if (loose.on) {
      loose.left = Math.max(0, loose.left - (performance.now() - loose.tick) / 1000);
      loose.tick = performance.now();
      if (!loose.left) {
        Object.assign(loose, { on: false, free: true, left: loose.min * 60 });
        burst("proud");
      }
    }
    const [text, part, icon, on, can] = {
      focus: () => [secs(timer.left), 1 - timer.left / timer.whole, timer.rest ? "coffee" : "target", timer.on, timer.on || timer.left < timer.whole],
      timer: () => [secs(Math.ceil(loose.left)), 1 - loose.left / (loose.min * 60), "hourglass", loose.on, !loose.free],
      watch: () => [secs(ran()), (ran() % 60) / 60, "timer", loose.going, ran() > 0],
    }[which]();
    fp.dataset.clock = which;
    fp.classList.toggle("rest", timer.rest && which === "focus");
    fp.classList.toggle("turns", which === "focus" && !timer.rest);
    fp.classList.toggle("setting", which === "timer" && loose.free);
    span.textContent = text;
    tail.textContent = which === "watch" && ran() > 0 ? `.${Math.floor(ran() * 10) % 10}` : "";
    span.append(tail);
    $("#ring").style.strokeDashoffset = RING * (1 - clamp(part, 0, 1));
    $("#ring").style.opacity = part > 0.002 ? 1 : 0;
    use($("#mid"), icon);
    use($("#run"), on ? "pause" : "play");
    $("#run").setAttribute("aria-label", on ? t("Pause") : t("Start"));
    $("#reset").disabled = !can;
    pressed($("#break"), timer.rest);
    pressed($("#focus"), !timer.rest);
    for (const b of all(".tabs button")) pressed(b, b.dataset.clock === which);
    const at = all(".strip button").map((b) => (pressed(b, +b.dataset.min === loose.min), +b.dataset.min)).indexOf(loose.min);
    if (at >= 0) $(".strip").style.setProperty("--i", at);
    $(".strip i").style.opacity = at < 0 ? 0 : 1;
    // Only a running stopwatch that somebody looks at counts in tenths.
    clearTimeout(tenths);
    if (which === "watch" && loose.going && state.at === "focus" && !document.hidden) tenths = setTimeout(clocks, 100);
  };
  const turn = (rest, on = true) => {
    const whole = rest ? 300 : 1500;
    Object.assign(timer, { rest, whole, left: whole, on });
  };
  const minutes = (m) => {
    loose.min = clamp(m, 1, 99);
    loose.left = loose.min * 60;
    clocks();
  };
  for (const b of all(".tabs button")) b.addEventListener("click", () => {
    loose.clock = b.dataset.clock;
    clocks();
  });
  for (const b of all(".strip button")) b.addEventListener("click", () => minutes(+b.dataset.min));
  $("#less").addEventListener("click", () => minutes(loose.min - 1));
  $("#more").addEventListener("click", () => minutes(loose.min + 1));
  $("#break").addEventListener("click", () => { if (!timer.rest) turn(true, timer.on); clocks(); });
  $("#focus").addEventListener("click", () => { if (timer.rest) turn(false, timer.on); clocks(); });
  $("#run").addEventListener("click", () => {
    if (loose.clock === "focus") timer.on = !timer.on;
    else if (loose.clock === "timer") Object.assign(loose, { on: !loose.on, free: false, tick: performance.now() });
    else {
      loose.run = ran();
      loose.going = !loose.going;
      loose.since = performance.now();
    }
    clocks();
  });
  $("#reset").addEventListener("click", () => {
    if (loose.clock === "focus") turn(timer.rest, false);
    else if (loose.clock === "timer") Object.assign(loose, { on: false, free: true, left: loose.min * 60 });
    else Object.assign(loose, { run: 0, going: false });
    clocks();
    $("#run").focus({ preventScroll: true });
  });

  // ---------- water ----------
  const glasses = { 6: 200, 7: 250, 8: 330, 9: 150, 10: 250 }, hour = new Date().getHours();
  $("#hours").innerHTML = Array.from({ length: 24 }, (_, h) => `<i style="left:${(h * 140 / 24 + 0.92).toFixed(2)}px"></i>`).join("") + [0, 6, 12, 18].map((h) => `<em style="left:${((h + 0.5) * 140 / 24).toFixed(2)}px">${h}</em>`).join("");
  const water = () => {
    const sum = Object.values(glasses).reduce((a, b) => a + b, 0), most = Math.max(500, ...Object.values(glasses));
    $("#litres").textContent = `${number(sum / 1000, 2)} L`;
    $("#goal").textContent = t("of {} · {}", `${number(1.5, 1)} L`, `${Math.floor(sum / 15)}%`);
    $("#level").style.setProperty("--at", clamp(sum / 1500, 0, 1));
    all("#hours i").forEach((b, h) => {
      const ml = glasses[h] || 0;
      b.className = ml ? (h === last ? "now" : "on") : "";
      b.style.height = `${ml ? (ml / most) * 62 : 2}px`;
    });
    return sum;
  };
  // Before the first made-up glass of the day, the last of those counts as now.
  const last = Math.max(hour, 10);
  $("#drink").addEventListener("click", () => {
    const before = water();
    glasses[last] = (glasses[last] || 0) + 250;
    burst(before < 1500 && water() >= 1500 ? "proud" : "sip");
    water();
  });
  const remind = () => {
    const on = $("#reminders").getAttribute("aria-checked") !== "true";
    $("#reminders").setAttribute("aria-checked", String(on));
    pressed($("#remind"), on);
  };
  $("#reminders").addEventListener("click", remind);
  $("#remind").addEventListener("click", remind);

  // ---------- tasks ----------
  const tasks = [[t("Water the plants"), "12:30", "--sky"], [t("Send the meeting notes"), "14:00", "--violet"], [t("Book the train tickets"), "15:30", "--sky"]];
  const list = $("#tasks");
  const tally = () => {
    const every = all("button", list), n = every.filter((b) => b.getAttribute("aria-pressed") === "true").length;
    $("#done").textContent = `${n}/${every.length} ${t("today")}`;
    return n === every.length;
  };
  const task = ([name, at, c], first) => {
    const li = document.createElement("li"), b = document.createElement("button");
    b.type = "button";
    b.style.setProperty("--c", `var(${c})`);
    b.innerHTML = `${ic("circle")}<b></b><span></span>`;
    $("b", b).textContent = name;
    $("span", b).textContent = at;
    pressed(b, false);
    b.addEventListener("click", () => {
      const on = b.getAttribute("aria-pressed") !== "true";
      pressed(b, on);
      use(b, on ? "checkcircle" : "circle");
      const done = tally();
      if (on) burst(done ? "party" : "proud");
    });
    li.append(b);
    first ? list.prepend(li) : list.append(li);
  };
  tasks.forEach((x) => task(x));
  $("#add").addEventListener("submit", (e) => {
    e.preventDefault();
    const box = $("#new-task"), name = box.value.trim();
    if (!name) return box.focus();
    task([name, "", "--violet"], true);
    list.scrollTop = 0;
    box.value = "";
    tally();
  });

  // ---------- shelf ----------
  const files = $("#files"), sp = page("shelf"), hungry = pill($("#zone canvas"), calm.matches, { sharp: 2.2 });
  hungry.tall(HIGH);
  hungry.h.v = HIGH;
  hungry.rest(true);
  const COLOURS = { pdf: "#d93a3f", docx: "#2767d8", txt: "#77747f", zip: "#c08a1e", mp3: "#c83a90", png: "#2f9e6e", jpg: "#2f9e6e" };
  const MOUNTAIN = '<svg viewBox="0 0 36 36" stroke="none" aria-hidden="true"><path fill="#7db4ee" d="M0 0h36v36H0z"/><circle cx="34" cy="8" r="3.500" fill="#ffd60a"/><path fill="#6f7d90" d="M0 34 15 11l16 25H0z"/><path fill="#2d4f4f" d="m16 36 12-18 8 11v7z"/></svg>';
  // A sheet with what it is on a label, as Windows shows a document.
  const sheet = (ext) => `<svg viewBox="0 0 36 36" stroke="none" aria-hidden="true"><path fill="#f4f6fb" d="M12 6h13a2 2 0 0 1 2 2v20a2 2 0 0 1-2 2H12a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z"/><path fill="${COLOURS[ext] || "#4b6bfb"}" opacity=".55" d="M14 10h9v2h-9zM14 14h9v2h-9z"/><rect x="6" y="17" width="${ext === "docx" ? 11 : 19}" height="11" rx="2" fill="${COLOURS[ext] || "#4b6bfb"}"/><text x="${ext === "docx" ? 11.5 : 15.5}" y="25" text-anchor="middle" fill="#fff" font-size="${ext === "docx" ? 8 : 7}" font-weight="700">${ext === "docx" ? "W" : (ext || "file").toUpperCase().slice(0, 4).replace(/[^A-Z0-9]/g, "")}</text></svg>`;
  let sure = 0;
  const count = () => {
    const n = files.children.length;
    $("#count").textContent = n === 1 ? t("1 item") : t("{} items", n);
    $("#count").classList.remove("name");
    sp.classList.toggle("empty", !n);
    files.style.setProperty("--n", n <= 4 ? 4 : n === 5 ? 5 : 4.5);
    clearTimeout(sure);
    sure = 0;
    $("#clear").classList.remove("sure");
    $("#clear").textContent = t("Remove all");
  };
  const weigh = (n) => (n < 1024 ? `${n} ${t("B")}` : n < 1048576 ? `${Math.round(n / 1024)} ${t("KB")}` : `${number(n / 1048576, 1)} ${t("MB")}`);
  const take = (li) => {
    if (li.dataset.blob) URL.revokeObjectURL(li.dataset.blob);
    li.remove();
  };
  const shelve = (name, bytes, { picture, end, art } = {}) => {
    const li = document.createElement("li"), dot = bytes === null ? 0 : name.lastIndexOf("."), ext = dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
    li.innerHTML = `<div class="pic">${picture ? "" : bytes === null ? ic("folder") : art || sheet(ext)}</div><b></b><span></span><button type="button">${ic("close")}</button>`;
    $("b", li).textContent = dot > 0 ? name.slice(0, dot) : name;
    const size = bytes === null ? t("Folder") : weigh(bytes);
    $("span", li).textContent = ext ? `${ext.toUpperCase().slice(0, 5)} · ${size}` : size;
    if (picture) {
      li.dataset.blob = picture;
      $(".pic", li).style.backgroundImage = `url("${picture}")`;
    }
    li.addEventListener("pointerenter", (e) => {
      if (e.pointerType !== "mouse") return;
      $("#count").textContent = `${name} · ${size}`;
      $("#count").classList.add("name");
    });
    li.addEventListener("pointerleave", () => sure || count());
    const off = $("button", li);
    off.setAttribute("aria-label", t("Take {} off the shelf", name));
    off.addEventListener("click", () => {
      take(li);
      count();
    });
    end ? files.append(li) : files.prepend(li);
    files.scrollTo({ left: 0 });
    count();
  };
  $("#clear").addEventListener("click", () => {
    if (sure) {
      [...files.children].forEach(take);
      return count();
    }
    $("#clear").classList.add("sure");
    $("#clear").textContent = t("Sure?");
    sure = setTimeout(count, 3000);
  });
  const SPARE = [[t("Concert ticket.pdf"), 88000], [t("Playlist.txt"), 2100], [t("Holiday.zip"), 5400000], [t("Voice note.mp3"), 1900000], [t("Map.pdf"), 412000]];
  shelve(t("Mountain.png"), 3100, { end: true, art: MOUNTAIN });
  shelve(t("Trip plan.docx"), 48000, { end: true });
  shelve(t("Budget.docx"), 48000, { end: true });
  shelve(t("Trip photos"), null, { end: true });
  // The mouth is open as long as something hangs over it, and then it swallows.
  const taking = (on) => {
    state.dragging = on;
    sp.classList.toggle("taking", on);
    hungry.rest(!on);
    if (on) hungry.cast([{ id: me.kind, kind: me.kind, tint: me.tint || null, moment: "catch" }]);
  };
  const swallow = (then) => {
    hungry.burst(hungry.actors.at(-1)?.id, "gulp");
    state.dragging = false;
    setTimeout(() => {
      taking(false);
      then();
    }, calm.matches ? 0 : 720);
  };
  function toss() {
    if (sp.classList.contains("taking")) return;
    const next = SPARE.shift();
    SPARE.push(next);
    taking(true);
    setTimeout(() => swallow(() => shelve(...next)), calm.matches ? 0 : 650);
  }
  const carries = (e) => e.dataTransfer?.types.includes("Files");
  addEventListener("dragover", (e) => {
    if (!carries(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
    if (!state.dragging) {
      const n = e.dataTransfer.items.length || 1;
      $("#zone span").textContent = n === 1 ? t("Drop to keep 1 item") : t("Drop to keep {} items", n);
      show("shelf");
      state.since = scrollY;
      taking(true);
    }
    hungry.lookAt(e.clientX, e.clientY);
  });
  addEventListener("dragleave", (e) => {
    if (state.dragging && !e.relatedTarget) taking(false);
  });
  addEventListener("drop", (e) => {
    if (!carries(e)) return;
    e.preventDefault();
    const some = [...e.dataTransfer.files].slice(0, 6);
    swallow(() => some.forEach((f) => shelve(f.name, f.size, { picture: f.type.startsWith("image/") ? URL.createObjectURL(f) : null })));
  });

  // ---------- AI helpers ----------
  const steps = [2, 3, 1];
  const helpers = all(".helper").map((el) => {
    const s = pill($("canvas", el), calm.matches, { sharp: 2.2 });
    s.rest(true);
    return { el, stage: s };
  });
  const work = () => helpers.forEach(({ el, stage: s }, i) => {
    const [m, text] = STEPS[steps[i]], { kind, tint } = el.dataset;
    s.cast([{ id: kind, kind, tint, moment: m }]);
    $("span", el).textContent = text;
  });

  // ---------- taskbar ----------
  const spot = (name) => $(`.panel[data-panel="${name}"]`);
  const panel = (name) => {
    state.panel = name;
    for (const b of all(".right [data-panel]")) pressed(b, b.dataset.panel === name);
    for (const p of all(".panel")) p.hidden = p.dataset.panel !== name;
    if (state.at === "taskbar") size();
  };
  for (const b of all(".right [data-panel]")) b.addEventListener("click", () => panel(b.dataset.panel));
  const level = () => (net.muted ? 0 : net.volume);
  const speaker = () => (!level() ? "volumemute" : net.volume < 50 ? "volumelow" : "volume");
  const louder = () => {
    use($('.right [data-panel="sound"]'), speaker());
    use($("#mute"), speaker());
    pressed($("#mute"), net.muted);
    const b = $("#quiet");
    if (!b) return;
    use(b, speaker());
    pressed(b, net.muted);
    $("#volume").style.setProperty("--c", net.muted ? "var(--faint)" : "var(--c-water)");
  };
  const slider = (label, value, c, id, then) => {
    const wrap = document.createDocumentFragment(), input = document.createElement("input"), out = document.createElement("output");
    Object.assign(input, { type: "range", min: 0, max: 100, value, id });
    input.setAttribute("aria-label", label);
    input.style.setProperty("--c", `var(${c})`);
    const set = () => {
      input.style.setProperty("--at", input.value / 100);
      out.textContent = `${input.value}%`;
    };
    input.addEventListener("input", () => {
      set();
      then?.(+input.value);
    });
    set();
    wrap.append(input, out);
    return wrap;
  };
  const OUTS = [[t("Speakers"), "volume"], ["Studio Buds", "headphones"]];
  const sound = () => {
    const el = spot("sound"), order = net.choosing ? [net.out, 1 - net.out] : [net.out];
    el.innerHTML = `<div class="line"><button class="lead-ic" id="quiet" type="button" aria-label="${t("Mute")}">${ic("volume")}</button></div>
      ${order.map((i, n) => `<button class="gear${n ? "" : " in"}" type="button" data-out="${i}"${n ? "" : ` aria-expanded="${net.choosing}"`}><i class="chip">${ic(OUTS[i][1])}</i><b>${OUTS[i][0]}</b><span>${n ? t("Use this one") : t("In use")}</span>${n ? "" : ic(net.choosing ? "chevronup" : "chevrondown")}</button>`).join("")}
      <div class="gap"></div><div class="line"><span class="lead-ic">${ic("mic")}</span></div>
      ${net.choosing ? "" : `<div class="rule"></div>${apps.map(([name, c]) => `<div class="line"><i class="app" style="--c:var(${c})">${name[0]}</i><span class="name">${name}</span></div>`).join("")}`}
      <div class="foot"><span class="pill" aria-hidden="true">${t("Sound settings")}</span></div>`;
    const lines = all(".line", el);
    lines[0].append(slider(t("Volume"), net.volume, "--c-water", "volume", (v) => {
      Object.assign(net, { volume: v, muted: false });
      louder();
      if (v > 95) state.soon = "loud";
    }));
    lines[1].append(slider(t("Microphone"), net.mic, "--coral", "mic", (v) => (net.mic = v)));
    lines.slice(2).forEach((l, i) => l.append(slider(apps[i][0], apps[i][2], apps[i][1], `app${i}`, (v) => (apps[i][2] = v))));
    $("#quiet").addEventListener("click", () => {
      net.muted = !net.muted;
      louder();
    });
    for (const b of all(".gear", el)) b.addEventListener("click", () => {
      net.out = +b.dataset.out;
      net.choosing = !net.choosing;
      sound();
      $(".gear", el).focus({ preventScroll: true });
      size();
    });
    louder();
  };
  const NETS = [["Garden House", 4, t("Saved")], ["Office 5G", 3, t("Saved")], ["Coffee Corner", 2, t("Open")]];
  const GEAR = [["Studio Buds", "headphones"], ["Travel Mouse", "mouse"]];
  const network = () => {
    const el = spot("net"), wifi = !net.devices && net.wifi, blue = net.blue && !wifi;
    const radio = (id, icon, title, on, text, chosen) => `<div class="radio${on ? " on" : ""}${chosen ? " chosen" : ""}"><button class="pick" type="button" data-pick="${id}" aria-label="${title}"></button><i class="disc">${ic(icon)}</i><b>${title}</b><span>${text}</span><button class="switch" type="button" role="switch" data-flip="${id}" aria-checked="${on}" aria-label="${title}"></button></div>`;
    const rows = wifi
      ? NETS.map(([name, n, known], i) => `<button type="button" data-net="${i}"${i === net.joined ? ' class="in"' : ""}><i class="signal">${[1, 2, 3, 4].map((b) => `<i${b <= n ? ' class="on"' : ""}></i>`).join("")}</i>${name}<span>${i === net.joined ? t("Connected") : i === net.joining ? t("Connecting…") : known}</span></button>`)
      : blue ? GEAR.map(([name, icon]) => `<button type="button" class="in">${ic(icon)}${name}<span>${t("Connected")}</span></button>`) : [];
    el.innerHTML = `<div class="radios">${radio("wifi", "wifi", t("Wi-Fi"), net.wifi, !net.wifi ? t("Off") : net.joined < 0 ? t("Not connected") : NETS[net.joined][0], wifi && net.blue)}${radio("blue", "bluetooth", "Bluetooth", net.blue, net.blue ? t("2 connected") : t("Off"), blue && net.wifi)}</div><div class="list${blue ? " gearlist" : ""}">${rows.join("")}</div><div class="foot">${wifi ? `<span class="tool" aria-hidden="true">${ic("reset")}</span>` : ""}<span class="pill" aria-hidden="true">${blue ? t("Bluetooth settings") : t("Network settings")}</span></div>`;
    use($('.right [data-panel="net"]'), net.wifi ? "wifi" : "wifioff");
    const again = (q) => {
      network();
      $(q, el)?.focus({ preventScroll: true });
      if (state.at === "taskbar") size();
    };
    for (const b of all("[data-flip]", el)) b.addEventListener("click", () => {
      net[b.dataset.flip] = !net[b.dataset.flip];
      again(`[data-flip="${b.dataset.flip}"]`);
    });
    for (const b of all("[data-pick]", el)) b.addEventListener("click", () => {
      if (!net[b.dataset.pick]) net[b.dataset.pick] = true;
      net.devices = b.dataset.pick === "blue";
      again(`[data-pick="${b.dataset.pick}"]`);
    });
    for (const b of all("[data-net]", el)) b.addEventListener("click", () => {
      const i = +b.dataset.net;
      if (i === net.joined || net.joining >= 0) return;
      net.joining = i;
      again(`[data-net="${i}"]`);
      setTimeout(() => {
        Object.assign(net, { joined: i, joining: -1 });
        const held = el.contains(document.activeElement);
        held ? again(`[data-net="${i}"]`) : network();
      }, 1100);
    });
  };
  let NOTES = [[t("Mail"), "--coral", t("Lunch on Friday?"), t("Shall we meet at noon at the usual place?"), t("5 min")], [t("Chat"), "--mint", "Emma", t("Sent you the pictures"), t("1 h")]];
  const notes = () => {
    const el = spot("notes"), n = NOTES.length;
    el.innerHTML = `<div class="head"><b>${t("Notifications")}</b><button class="pill" id="dnd" type="button" aria-pressed="${net.quiet}">${ic(net.quiet ? "moonfill" : "moon")}${t("Do not disturb")}</button>${n ? `<button class="pill" id="sweep" type="button">${t("Clear all")}</button>` : ""}</div>${n ? NOTES.map(([app, c, title, text, when], i) => `<div class="from"><i class="app" style="--c:var(${c})">${app[0]}</i>${app}</div><div class="note"><b>${title}</b><p>${text}</p><span>${when}</span><button type="button" data-note="${i}" aria-label="${t("Clear {}", title)}">${ic("close")}</button></div>`).join("") : `<div class="calm">${ic("bell")}${t("Nothing new")}</div>`}`;
    const badge = $("#badge");
    badge.classList.toggle("off", !n);
    if (n) badge.textContent = n;
    const again = () => {
      notes();
      $("#dnd").focus({ preventScroll: true });
      size();
    };
    $("#dnd").addEventListener("click", () => {
      net.quiet = !net.quiet;
      again();
    });
    $("#sweep")?.addEventListener("click", () => {
      NOTES = [];
      again();
    });
    for (const b of all("[data-note]", el)) b.addEventListener("click", () => {
      NOTES.splice(+b.dataset.note, 1);
      again();
    });
  };

  // ---------- mascots ----------
  const KINDS = [["bolitas", "Bolitas"], ["michi", "Michi"], ["pixel", "Pixel"], ["boo", t("Boo")], ["kero", "Kero"], ["ollie", "Ollie"], ["nimbi", "Nimbi"], ["spike", t("Spike")], ["pinchy", t("Pinchy")], ["bibi", "Bibi"]];
  const minis = [];
  const faces = () => minis.forEach((s, i) => s.cast([{ id: KINDS[i][0], kind: KINDS[i][0], tint: me.tint, moment: "idle" }]));
  const choose = () => {
    all(".mini").forEach((b, i) => pressed(b, KINDS[i][0] === me.kind));
    for (const b of all("#tints button")) pressed(b, (b.dataset.tint || null) === me.tint);
    paint();
    act();
  };
  // Drawn the first time somebody wants to see them.
  function cast() {
    if (minis.length) return;
    for (const [kind, name] of KINDS) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "mini";
      b.title = name;
      b.setAttribute("aria-label", name);
      b.innerHTML = "<canvas></canvas>";
      $("#cast").append(b);
      minis.push(pill(b.firstChild, true, { wide: 75 }));
      b.addEventListener("click", () => {
        me.kind = kind;
        choose();
      });
    }
    for (const tint of [null, ...Object.keys(TINT)]) {
      const b = document.createElement("button");
      b.type = "button";
      if (tint) b.dataset.tint = tint;
      b.style.setProperty("--c", tint ? TINT[tint] : "linear-gradient(90deg, #f5f5f5 50%, #64d2ff 0)");
      b.setAttribute("aria-label", tint ? t(tint[0].toUpperCase() + tint.slice(1)) : t("Its own colours"));
      b.addEventListener("click", () => {
        me.tint = tint;
        faces();
        choose();
      });
      $("#tints").append(b);
    }
    faces();
    choose();
  }

  // ---------- time, and nodding off ----------
  const clock = () => {
    const now = new Date();
    for (const el of all(".time", notch)) el.textContent = now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
    for (const el of all(".date", notch)) el.textContent = now.toLocaleDateString();
  };
  let quiet = 0;
  const awake = () => {
    quiet = 0;
    if (!state.asleep) return;
    state.asleep = false;
    act();
  };
  for (const name of ["pointermove", "pointerdown", "keydown", "scroll"]) addEventListener(name, awake, { passive: true });
  addEventListener("pointermove", (e) => {
    if (e.pointerType === "mouse") stage.lookAt(e.clientX, e.clientY);
  }, { passive: true });
  setInterval(() => {
    if (document.hidden) return;
    clock();
    if (song.on) {
      song.at = (song.at + 1) % SONGS[song.n].long;
      if (state.at === "music") music();
    }
    if (timer.on && (timer.left -= 1) <= 0) {
      turn(!timer.rest);
      burst("proud");
    }
    clocks();
    quiet += 1;
    if (state.at === "ai" && quiet % 3 === 0) {
      const i = (quiet / 3) % 3;
      steps[i] = (steps[i] + 1) % STEPS.length;
      work();
    }
    if (quiet > 45 && !state.asleep && moment() === "idle") {
      state.asleep = true;
      act();
    }
  }, 1000);

  // ---------- the rest of the page ----------
  const langs = $(".langs");
  document.addEventListener("click", (e) => {
    if (!langs.contains(e.target)) langs.open = false;
  });
  langs.addEventListener("keydown", (e) => {
    if (e.key === "Escape") langs.open = false;
  });
  // The film: nothing of it is fetched before the press.
  const film = $(".film video"), play = $(".film button");
  film.controls = false;
  play.hidden = false;
  play.addEventListener("click", () => film.play());
  film.addEventListener("play", () => {
    play.hidden = true;
    film.controls = true;
  });
  // Glad you came all the way.
  new IntersectionObserver((e, me) => {
    if (!e.at(-1).isIntersecting) return;
    me.disconnect();
    if (!state.at) burst("party", 3);
  }, { threshold: 0.6 }).observe($("#end"));
  // Where the page has a big download button of its own, the small one goes.
  new IntersectionObserver((e) => document.body.classList.toggle("ending", e.at(-1).isIntersecting)).observe($("#end .button"));

  clock(); music(); clocks(); water(); tally(); count(); work(); sound(); network(); notes(); panel("sound");
  pages.forEach((p) => (p.inert = true));
  $("#dp").inert = true;
  size();
  act();
  // A link from elsewhere can open a page of it: ./#shelf
  const wanted = () => views.includes(location.hash.slice(1)) && show(location.hash.slice(1));
  addEventListener("hashchange", wanted);
  wanted();
  // One look over the edge, so that you see somebody is in there.
  if (!state.at && !calm.matches) setTimeout(() => state.at || state.down || scrollY > 80 || burst("petted"), 1100);
})();
