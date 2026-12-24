// Writes an animated PNG from the frames make-clips.ps1 saved, without any
// dependency: lossless, and each frame only holds what changed.
//   node apng.mjs <frames folder> <out.png> [max width]
import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

const [dir, out, maxWidth = "900"] = process.argv.slice(2);
if (!dir || !out) throw new Error("usage: node apng.mjs <frames folder> <out.png> [max width]");

const table = new Int32Array(256).map((_, n) => {
  for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});
const crc = (b) => {
  let c = -1;
  for (const x of b) c = table[(c ^ x) & 255] ^ (c >>> 8);
  return (c ^ -1) >>> 0;
};
const u32 = (...v) => {
  const b = Buffer.alloc(4 * v.length);
  v.forEach((x, i) => b.writeUInt32BE(x >>> 0, 4 * i));
  return b;
};
const chunk = (type, data) => {
  const body = Buffer.concat([Buffer.from(type), data]);
  return Buffer.concat([u32(data.length), body, u32(crc(body))]);
};

// 8-bit RGB or RGBA, not interlaced: what System.Drawing writes. Gives RGB.
function read(file) {
  const b = fs.readFileSync(file);
  let w, h, n, p = 8;
  const data = [];
  while (p < b.length) {
    const len = b.readUInt32BE(p), type = b.toString("latin1", p + 4, p + 8), d = b.subarray(p + 8, p + 8 + len);
    if (type === "IHDR") {
      [w, h] = [d.readUInt32BE(0), d.readUInt32BE(4)];
      if (d[8] !== 8 || (d[9] !== 2 && d[9] !== 6) || d[12]) throw new Error(`unsupported PNG: ${file}`);
      n = d[9] === 2 ? 3 : 4;
    } else if (type === "IDAT") data.push(d);
    p += len + 12;
  }
  const raw = zlib.inflateSync(Buffer.concat(data));
  const line = w * n, px = Buffer.alloc(line * h);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (line + 1)];
    for (let x = 0; x < line; x++) {
      const a = x >= n ? px[y * line + x - n] : 0;
      const up = y ? px[(y - 1) * line + x] : 0;
      const c = x >= n && y ? px[(y - 1) * line + x - n] : 0;
      let pred = 0;
      if (f === 1) pred = a;
      else if (f === 2) pred = up;
      else if (f === 3) pred = (a + up) >> 1;
      else if (f === 4) {
        const q = a + up - c, pa = Math.abs(q - a), pb = Math.abs(q - up), pc = Math.abs(q - c);
        pred = pa <= pb && pa <= pc ? a : pb <= pc ? up : c;
      }
      px[y * line + x] = raw[y * (line + 1) + 1 + x] + pred;
    }
  }
  if (n === 3) return { w, h, px };
  const rgb = Buffer.alloc(w * h * 3);
  for (let i = 0; i < w * h; i++) px.copy(rgb, i * 3, i * 4, i * 4 + 3);
  return { w, h, px: rgb };
}

// Box filter down to the wanted width.
function shrink(img, max) {
  if (img.w <= max) return img;
  const k = img.w / max, w = max, h = Math.round(img.h / k), px = Buffer.alloc(w * h * 3);
  for (let y = 0; y < h; y++) {
    const y0 = y * k, y1 = Math.min((y + 1) * k, img.h);
    for (let x = 0; x < w; x++) {
      const x0 = x * k, x1 = Math.min((x + 1) * k, img.w);
      const sum = [0, 0, 0];
      let area = 0;
      for (let j = Math.floor(y0); j < y1; j++)
        for (let i = Math.floor(x0); i < x1; i++) {
          const a = (Math.min(i + 1, x1) - Math.max(i, x0)) * (Math.min(j + 1, y1) - Math.max(j, y0));
          const at = (j * img.w + i) * 3;
          for (let c = 0; c < 3; c++) sum[c] += img.px[at + c] * a;
          area += a;
        }
      for (let c = 0; c < 3; c++) px[(y * w + x) * 3 + c] = Math.round(sum[c] / area);
    }
  }
  return { w, h, px };
}

// The smallest rectangle that differs, or null.
function changed(a, b) {
  let x0 = a.w, y0 = a.h, x1 = -1, y1 = -1;
  for (let y = 0; y < a.h; y++) {
    const s = y * a.w * 3, e = s + a.w * 3;
    if (a.px.compare(b.px, s, e, s, e) === 0) continue;
    y0 = Math.min(y0, y);
    y1 = y;
    for (let x = 0; x < a.w; x++) {
      const i = s + x * 3;
      if (a.px[i] !== b.px[i] || a.px[i + 1] !== b.px[i + 1] || a.px[i + 2] !== b.px[i + 2]) {
        x0 = Math.min(x0, x);
        x1 = Math.max(x1, x);
      }
    }
  }
  return y1 < 0 ? null : { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}

// Compressed scanlines of a rectangle, choosing per row the filter whose
// output is closest to zero.
function pack(img, r) {
  const line = r.w * 3, outBuf = Buffer.alloc((line + 1) * r.h);
  const rows = [0, 1, 2].map(() => Buffer.alloc(line));
  for (let y = 0; y < r.h; y++) {
    const at = ((r.y + y) * img.w + r.x) * 3, above = at - img.w * 3;
    const cost = [0, 0, 0];
    for (let x = 0; x < line; x++) {
      const v = img.px[at + x];
      const f = [v, v - (x >= 3 ? img.px[at + x - 3] : 0), v - (y ? img.px[above + x] : 0)];
      for (let k = 0; k < 3; k++) {
        rows[k][x] = f[k];
        cost[k] += rows[k][x] < 128 ? rows[k][x] : 256 - rows[k][x];
      }
    }
    const best = cost.indexOf(Math.min(...cost));
    outBuf[y * (line + 1)] = best;
    rows[best].copy(outBuf, y * (line + 1) + 1);
  }
  return zlib.deflateSync(outBuf, { level: 9 });
}

const files = fs.readdirSync(dir).filter((f) => /^f\d+\.png$/.test(f)).sort();
if (!files.length) throw new Error(`no frames in ${dir}`);
const delaysFile = path.join(dir, "delays.txt");
const delays = fs.existsSync(delaysFile) ? fs.readFileSync(delaysFile, "utf8").trim().split(/\s+/).map(Number) : [];

const frames = [];
let prev = null;
files.forEach((f, i) => {
  const img = shrink(read(path.join(dir, f)), Number(maxWidth));
  const ms = delays[i] ?? 40;
  const r = prev ? changed(prev, img) : { x: 0, y: 0, w: img.w, h: img.h };
  if (r) frames.push({ r, ms, data: pack(img, r) });
  else frames.at(-1).ms += ms;
  prev = img;
});

let seq = 0;
const parts = [
  Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
  chunk("IHDR", Buffer.concat([u32(prev.w, prev.h), Buffer.from([8, 2, 0, 0, 0])])),
  chunk("acTL", u32(frames.length, 0)),
];
frames.forEach(({ r, ms, data }, i) => {
  const delay = Buffer.alloc(6);
  delay.writeUInt16BE(Math.min(ms, 65535), 0);
  delay.writeUInt16BE(1000, 2); // milliseconds; dispose none, blend source
  parts.push(chunk("fcTL", Buffer.concat([u32(seq++, r.w, r.h, r.x, r.y), delay])));
  parts.push(i === 0 ? chunk("IDAT", data) : chunk("fdAT", Buffer.concat([u32(seq++), data])));
});
parts.push(chunk("IEND", Buffer.alloc(0)));
const png = Buffer.concat(parts);
fs.writeFileSync(out, png);
console.log(`${out}: ${frames.length} frames, ${(png.length / 1024).toFixed(0)} KiB`);
