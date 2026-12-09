// Synthesised sound effects (no audio files shipped). Water drops follow the
// physical "plink" of a bubble: a sine whose pitch glides up quickly while it
// decays. A small Schroeder reverb adds a room so the sound is not dry.
//
//   alert — two drops followed by a soft glass "ting" (the glass is empty)
//   drink — a short burst of bubbles, like water filling the glass

const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const RATE = 48000;

// Deterministic noise so every build of the sound is identical.
function rng(seed) {
  let x = seed >>> 0;
  return () => ((x = (x * 1664525 + 1013904223) >>> 0) / 4294967296) * 2 - 1;
}

// One drop: pitch rises from f0 to f0*rise over ~the decay time.
function drop(buf, at, { f0 = 900, rise = 2.2, decay = 0.035, vol = 0.6 } = {}) {
  const start = Math.floor(at * RATE);
  const len = Math.floor(decay * 7 * RATE);
  let phase = 0;
  for (let i = 0; i < len && start + i < buf.length; i++) {
    const t = i / RATE;
    const f = f0 * (1 + (rise - 1) * (1 - Math.exp(-t / decay)));
    phase += (2 * Math.PI * f) / RATE;
    const env = Math.min(1, t / 0.0015) * Math.exp(-t / decay);
    buf[start + i] += Math.sin(phase) * env * vol;
  }
  // Tiny lowpassed "tick" where the drop hits the surface.
  const noise = rng(Math.floor(f0 * 7));
  let lp = 0;
  for (let i = 0; i < RATE * 0.004 && start + i < buf.length; i++) {
    lp += (noise() - lp) * 0.25;
    buf[start + i] += lp * vol * 0.35 * (1 - i / (RATE * 0.004));
  }
}

// Glass tap: a few inharmonic partials with long, soft decay.
function ting(buf, at, { f = 1760, vol = 0.22 } = {}) {
  const start = Math.floor(at * RATE);
  const partials = [[1, 1, 0.9], [2.32, 0.45, 0.5], [4.25, 0.2, 0.25]];
  for (let i = 0; start + i < buf.length; i++) {
    const t = i / RATE;
    let v = 0;
    for (const [mul, amp, dec] of partials) v += Math.sin(2 * Math.PI * f * mul * t) * amp * Math.exp(-t / dec);
    buf[start + i] += v * vol * Math.min(1, t / 0.003);
  }
}

function reverb(dry, wet = 0.28) {
  const combs = [0.0297, 0.0371, 0.0411, 0.0437].map((d) => ({ buf: new Float32Array(Math.floor(d * RATE)), i: 0, lp: 0 }));
  const aps = [0.005, 0.0017].map((d) => ({ buf: new Float32Array(Math.floor(d * RATE)), i: 0 }));
  const out = new Float32Array(dry.length);
  for (let n = 0; n < dry.length; n++) {
    let s = 0;
    for (const c of combs) {
      const y = c.buf[c.i];
      c.lp = y * 0.6 + c.lp * 0.4; // damping
      c.buf[c.i] = dry[n] + c.lp * 0.74;
      c.i = (c.i + 1) % c.buf.length;
      s += y;
    }
    s *= 0.25;
    for (const a of aps) {
      const y = a.buf[a.i];
      a.buf[a.i] = s + y * 0.5;
      a.i = (a.i + 1) % a.buf.length;
      s = y - s * 0.5;
    }
    out[n] = dry[n] + s * wet;
  }
  return out;
}

function toWav(samples, peak = 0.55) {
  let max = 0;
  for (const v of samples) max = Math.max(max, Math.abs(v));
  const gain = max > 0 ? peak / max : 1;
  const fadeLen = Math.floor(RATE * 0.05);
  const data = Buffer.alloc(samples.length * 2);
  for (let i = 0; i < samples.length; i++) {
    const fade = Math.min(1, (samples.length - i) / fadeLen);
    data.writeInt16LE(Math.round(samples[i] * gain * fade * 32767), i * 2);
  }
  const h = Buffer.alloc(44);
  h.write("RIFF", 0); h.writeUInt32LE(36 + data.length, 4); h.write("WAVE", 8);
  h.write("fmt ", 12); h.writeUInt32LE(16, 16); h.writeUInt16LE(1, 20); h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24); h.writeUInt32LE(RATE * 2, 28); h.writeUInt16LE(2, 32); h.writeUInt16LE(16, 34);
  h.write("data", 36); h.writeUInt32LE(data.length, 40);
  return Buffer.concat([h, data]);
}

function alertSound() {
  const b = new Float32Array(Math.floor(RATE * 1.6));
  drop(b, 0.0, { f0: 1050, rise: 2.0, decay: 0.04, vol: 0.7 });
  drop(b, 0.2, { f0: 820, rise: 2.3, decay: 0.045, vol: 0.6 });
  ting(b, 0.42, { f: 1568, vol: 0.3 });
  return toWav(reverb(b, 0.3));
}

function drinkSound() {
  const b = new Float32Array(Math.floor(RATE * 0.9));
  const bubbles = [[0.0, 700, 0.7], [0.06, 980, 0.55], [0.11, 820, 0.5], [0.17, 1200, 0.45], [0.24, 1050, 0.35]];
  for (const [at, f0, vol] of bubbles) drop(b, at, { f0, rise: 1.9, decay: 0.03, vol });
  return toWav(reverb(b, 0.25), 0.45);
}

const FILES = {
  alert: path.join(os.tmpdir(), "opendeck-waterreminder-alert.wav"),
  drink: path.join(os.tmpdir(), "opendeck-waterreminder-drink.wav"),
};

function writeSounds() {
  fs.writeFileSync(FILES.alert, alertSound());
  fs.writeFileSync(FILES.drink, drinkSound());
}

module.exports = { FILES, writeSounds, alertSound, drinkSound };
