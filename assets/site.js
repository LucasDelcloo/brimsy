// The only thing to change when a release is published: set this to true.
const RELEASED = true;
// Clips that exist in assets/clips/ (without ".png"), for example "tour".
const CLIPS = [];

const REPO = "LucasDelcloo/brimsy";
const PAGE = `https://github.com/${REPO}/releases/latest`;
const body = document.body;
const text = body.dataset;

// The list of languages closes with Escape or a press elsewhere.
const langs = document.querySelector(".langs");
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") langs.open = false;
});
document.addEventListener("click", (e) => {
  if (!langs.contains(e.target)) langs.open = false;
});

// Clips. With "reduce motion" they wait for a press; they can always be stopped.
if (CLIPS.length) document.getElementById("clips").closest("section").hidden = false;
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
for (const figure of document.querySelectorAll("figure[data-clip]")) {
  const name = figure.dataset.clip;
  if (!CLIPS.includes(name)) {
    figure.remove();
    continue;
  }
  const screen = figure.querySelector(".screen");
  const img = new Image();
  img.alt = figure.querySelector("figcaption").textContent;
  img.loading = "lazy";
  const button = document.createElement("button");
  button.type = "button";
  const show = (on) => {
    if (on) {
      img.src = `${text.clips}${name}.png`;
      screen.replaceChildren(img, button);
    } else {
      screen.replaceChildren(button);
    }
    button.textContent = on ? text.stop : text.play;
    button.onclick = () => show(!on);
  };
  show(!still);
}

// Downloads and release notes, from GitHub, once there is something to show.
async function releases() {
  for (const a of document.querySelectorAll("[data-source]")) a.hidden = false;
  const links = [...document.querySelectorAll("[data-asset]")];
  for (const a of links) {
    a.href = PAGE;
    a.removeAttribute("aria-disabled");
    a.hidden = false;
    if (a.dataset.asset === "x64") a.textContent = text.download;
  }
  const box = document.getElementById("releases");
  const say = (s) => {
    const p = document.createElement("p");
    p.textContent = s;
    box.replaceChildren(p);
  };
  say(text.loading);
  try {
    const response = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=3`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) throw new Error(String(response.status));
    const list = (await response.json()).filter((r) => !r.draft && !r.prerelease);
    if (!list.length) return say(text.none);

    for (const a of links) {
      const asset = list[0].assets.find((x) => x.name.endsWith(`-${a.dataset.asset}-setup.exe`));
      if (asset && asset.browser_download_url.startsWith(`https://github.com/${REPO}/`)) a.href = asset.browser_download_url;
    }
    // Plain text only: nothing from the answer is read as HTML.
    box.replaceChildren(
      ...list.map((r) => {
        const item = document.createElement("article");
        item.className = "release";
        const title = document.createElement("h3");
        title.textContent = r.name || r.tag_name;
        const when = document.createElement("time");
        when.dateTime = r.published_at;
        when.textContent = new Date(r.published_at).toLocaleDateString(text.lang, { dateStyle: "long" });
        const notes = document.createElement("p");
        notes.lang = "en";
        // The box scrolls, so the keyboard has to reach it.
        notes.tabIndex = 0;
        notes.textContent = (r.body || "")
          .replace(/\r/g, "")
          .replace(/^#+\s*/gm, "")
          .replace(/^- /gm, "• ")
          .replace(/\*\*|`/g, "")
          .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1");
        item.append(title, when, notes);
        return item;
      }),
    );
  } catch {
    say(text.fail);
  }
}
if (RELEASED) releases();
