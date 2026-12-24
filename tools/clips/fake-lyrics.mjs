// A stand-in for LRCLIB with made-up lyrics. Listens on 127.0.0.1 only.
//   node fake-lyrics.mjs <port>
import http from "node:http";

const lines = [
  "Paper lanterns on the water",
  "Drifting slowly past the pier",
  "Every window holds a colour",
  "Every evening brings you near",
  "Count the lights along the harbour",
  "One for morning, two for rain",
  "Fold the night into your pocket",
  "Set it floating once again",
];
const stamp = (s) => `[${String(Math.floor(s / 60)).padStart(2, "0")}:${(s % 60).toFixed(2).padStart(5, "0")}]`;
const synced = lines.map((l, i) => `${stamp(10 + i * 2.6)}${l}`).join("\n");

http.createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  const record = {
    id: 1,
    trackName: url.searchParams.get("track_name") ?? "Paper Lanterns",
    artistName: url.searchParams.get("artist_name") ?? "The Example Band",
    duration: Number(url.searchParams.get("duration") ?? 184),
    instrumental: false,
    plainLyrics: lines.join("\n"),
    syncedLyrics: synced,
  };
  res.setHeader("content-type", "application/json");
  res.end(JSON.stringify(url.pathname.endsWith("/search") ? [record] : record));
}).listen(Number(process.argv[2]), "127.0.0.1");
