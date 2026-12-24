// The only thing to change when a release is published: set this to true.
const RELEASED = false;
// Clips that exist in assets/clips/ (without ".png"), for example "tour".
const CLIPS = [];

const REPO = "LucasDelcloo/brimling";
const PAGE = `https://github.com/${REPO}/releases/latest`;
const body = document.body;
const text = body.dataset;

// The notch also opens with a tap or the keyboard; Escape or a tap elsewhere closes it.
const notch = document.querySelector(".notch");
const setOpen = (open) => {
  notch.classList.toggle("open", open);
  notch.setAttribute("aria-expanded", String(open));
};
notch.addEventListener("click", () => setOpen(!notch.classList.contains("open")));
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  setOpen(false);
  notch.blur();
  const langs = document.querySelector(".langs");
  langs.open = false;
});
document.addEventListener("click", (e) => {
  if (!notch.contains(e.target)) setOpen(false);
});

// Clips. With "reduce motion" they wait for a press; they can always be stopped.
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
for (const figure of document.querySelectorAll("figure[data-clip]")) {
  const name = figure.dataset.clip;
  if (!CLIPS.includes(name)) continue;
  const screen = figure.querySelector(".screen");
  const idle = [...screen.children];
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
      screen.replaceChildren(...idle.filter((n) => !n.matches(".soon")), button);
    }
    button.textContent = on ? text.stop : text.play;
    button.onclick = () => show(!on);
  };
  show(!still);
}

// Downloads and release notes, from GitHub, once there is something to show.
async function releases() {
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
