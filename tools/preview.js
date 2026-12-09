// Renders preview PNG frames + docs GIF of all animation states (needs rsvg-convert + ImageMagick).
// Usage: node tools/preview.js <outdir>
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { renderKey } = require("../io.github.mspiechowicz.waterreminder.sdPlugin/render.js");
const out = process.argv[2] || "preview";
fs.mkdirSync(out, { recursive: true });
const frames = [];
let n = 0;
const emit = (svg) => {
  const f = path.join(out, `f${String(n++).padStart(4, "0")}`);
  fs.writeFileSync(f + ".svg", svg);
  execFileSync("rsvg-convert", ["-w", "144", "-h", "144", f + ".svg", "-o", f + ".png"]);
  frames.push(f + ".png");
};
const fps = 15;
// idle: drain from full to empty (time-lapse), waves keep moving
for (let i = 0; i < 60; i++) { const frac = 1 - i / 59; emit(renderKey({ mode: "idle", frac, remaining: frac * 3600, count: 3, goal: 8 }, i / fps)); }
for (let i = 0; i < 45; i++) emit(renderKey({ mode: "alert" }, i / fps));
for (let i = 0; i < 27; i++) emit(renderKey({ mode: "refill", from: 0, progress: i / 26, count: 4, goal: 8 }, i / fps));
for (let i = 0; i < 15; i++) emit(renderKey({ mode: "idle", frac: 1, remaining: 3600, count: 4, goal: 8 }, (27 + i) / fps));
// hold: the undo ring, then the reset ring, then the reset flash with 0/8
for (let i = 0; i < 45; i++) emit(renderKey({ mode: "idle", frac: 1, remaining: 3600, count: 4, goal: 8, hold: { ms: i * (3000 / 45), undoMs: 800, resetMs: 3000, canUndo: true } }, (42 + i) / fps));
for (let i = 0; i < 15; i++) emit(renderKey({ mode: "idle", frac: 1, remaining: 3600, count: 0, goal: 8, flash: Math.max(0, 1 - i / 6) }, (87 + i) / fps));
execFileSync("magick", ["-delay", String(100 / fps), "-loop", "0", ...frames, path.join(out, "preview.gif")]);
execFileSync("magick", [frames[0], frames[30], frames[55], frames[70], frames[110], frames[125], "+append", path.join(out, "strip.png")]);
console.log("wrote", path.join(out, "preview.gif"), path.join(out, "strip.png"));
