// Builds the five languages in site/ out of the English pages beside it: node tools/site/maak.mjs
// A sentence without a translation stops it, so that no page is half English.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { ROWS } from "./woorden.mjs";
import { NEWS } from "./nieuws.mjs";
const HERE = dirname(fileURLToPath(import.meta.url)), OUT = join(HERE, "../../site");
const LANGS = [["en", "English"], ["es", "Español"], ["nl", "Nederlands"], ["de", "Deutsch"], ["fr", "Français"]];
const LIVE = "https://lucasdelcloo.github.io/brimsy/";
const KEEP = /^(Brimsy|EN|GitHub|Rusty Files|Claude Code|Codex|Antigravity|Get-FileHash.*|brimsy\.exe.*|[\d\s%/.]+|English|Español|Nederlands|Deutsch|Français)$/;
const rows = [...ROWS, ...NEWS], faults = [];
for (const r of rows) if (r.length !== 5 || r.some((x) => !x)) faults.push(`row: ${r[0]}`);
const seen = new Set();
for (const [en] of rows) seen.has(en) ? faults.push(`twice: ${en}`) : seen.add(en);
// French and the others keep a mark and its word on one line.
const polish = (s, l) => (l === "en" ? s : (l === "fr" ? s.replace(/ ([?!:;])(?!\/)/g, "\u00a0$1") : s).replace(/(\p{L})'(?=[\p{L}\s<])/gu, "$1’").replace(/(\d) %/g, "$1\u00a0%").replace(/(\d) (MB|Mo)\b/g, "$1\u00a0$2"));
const js = readFileSync(join(OUT, "assets/notch.js"), "utf8");
const used = [...js.matchAll(/\bt\("([^"]+)"/g)].map((m) => m[1]).concat(["White", "Orange", "Yellow", "Green", "Blue", "Purple", "Pink"]);
for (const w of used) if (!seen.has(w)) faults.push(`notch.js: ${w}`);
const order = rows.map((r, i) => [r[0], i]).sort((a, b) => b[0].length - a[0].length);
for (const page of ["index", "help", "whats-new"]) {
  const src = readFileSync(join(HERE, `${page}.html`), "utf8").replace(/\r/g, "");
  // Mark every known sentence once, then fill the marks in per language.
  const parts = src.split(/(<script>[\s\S]*?<\/script>)/);
  const marked = parts.map((p) => {
    if (p.startsWith("<script>")) return p;
    for (const [en, i] of order) {
      p = p.split(`>${en}<`).join(`>\u0001${i}\u0002<`).split(`="${en}"`).join(`="\u0001${i}\u0002"`);
    }
    return p;
  }).join("");
  const left = marked.replace(/<script>[\s\S]*?<\/script>|<style>[\s\S]*?<\/style>|<!--[\s\S]*?-->/g, "");
  for (const m of left.matchAll(/>([^<>\u0001]*[A-Za-z]{2}[^<>\u0001]*)</g)) if (!KEEP.test(m[1].trim())) faults.push(`${page}: ${m[1].trim()}`);
  for (const m of left.matchAll(/(?:aria-label|alt|placeholder|title)="([^"\u0001]*[A-Za-z]{2}[^"\u0001]*)"/g)) if (!KEEP.test(m[1])) faults.push(`${page} attr: ${m[1]}`);
  LANGS.forEach(([l], n) => {
    const up = l === "en" ? "" : "../", file = page === "index" ? "" : `${page}.html`, at = (x) => (x === "en" ? "" : `${x}/`);
    let h = marked.replace(/\u0001(\d+)\u0002/g, (_, i) => polish(rows[i][n], l).replace(/"(?=[^<>]*$)/g, '"'));
    const list = LANGS.map(([x, name]) => `<li><a href="${up}${at(x)}${file || "index.html"}" lang="${x}" hreflang="${x}"${x === l ? ' aria-current="page"' : ""}>${name}</a></li>`).join("");
    const label = ["Language: English", "Idioma: español", "Taal: Nederlands", "Sprache: Deutsch", "Langue : français"][n];
    h = h.replace("<!--langs-->", `<details class="langs"><summary aria-label="${label}"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0M3 12h18M12 3c5 5.400 5 12.600 0 18M12 3c-5 5.400-5 12.600 0 18"/></svg>${l.toUpperCase()}</summary><ul>${list}</ul></details>`);
    h = h.replace('<html lang="en">', `<html lang="${l}">`).replace(/\b(src|href|srcset|poster)="assets\//g, `$1="${up}assets/`);
    h = h.replace(/(shots\/[a-z-]+)-en\.webp/g, `$1-${l}.webp`).replace(/assets\/card\.png/g, `assets/card-${l}.png`);
    h = h.replace(/(rel="canonical" href|og:url" content)="[^"]*"/g, `$1="${LIVE}${at(l)}${file}"`);
    const others = [...LANGS.map(([x]) => x), "x-default"].map((x) => `<link rel="alternate" hreflang="${x}" href="${LIVE}${x === "x-default" ? "" : at(x)}${file}">`).join("\n");
    h = h.replace('<link rel="stylesheet"', () => `${others}\n<link rel="stylesheet"`);
    if (page === "index" && l !== "en") {
      const words = Object.fromEntries(used.map((w) => [w, polish((rows.find((r) => r[0] === w) || [])[n] || "", l)]));
      h = h.replace(/<script src="[^"]*notch\.js">/, (s) => `<script>window.brimsyWords = ${JSON.stringify(words)};</script>\n${s}`);
    }
    for (const m of h.matchAll(/(?:src|srcset|poster)="([^"]+)"/g)) if (!existsSync(join(OUT, l === "en" ? "" : l, m[1]))) faults.push(`${l}/${page}: no ${m[1]}`);
    mkdirSync(join(OUT, l === "en" ? "" : l), { recursive: true });
    writeFileSync(join(OUT, l === "en" ? "" : l, `${page}.html`), h);
  });
}
console.log(faults.length ? [...new Set(faults)].join("\n") : "five languages, nothing missing");
process.exitCode = faults.length ? 1 : 0;
