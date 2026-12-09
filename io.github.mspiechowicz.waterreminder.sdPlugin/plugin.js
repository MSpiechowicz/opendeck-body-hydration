// WaterReminder for OpenDeck — an animated glass of water on a deck key that slowly
// drains over the reminder interval. When it is empty the key turns into a pulsing
// "DRINK!" alert; press the key after drinking to refill it (+1 to today's count).
// Hold the key: let go after ~1 s to undo the last drink, or keep holding for 3 s to
// reset today's count. A ring on the key shows which one will happen.
//
// Stream Deck SDK v2 protocol over the local WebSocket. Zero dependencies: Node >= 22
// ships a global WebSocket client. Frames are SVGs pushed with setImage.

const fs = require("node:fs");
const { spawn } = require("node:child_process");
const { renderKey } = require("./render.js");
const { FILES: SOUNDS, writeSounds } = require("./sound.js");

// ---------- CLI args (-port N -pluginUUID U -registerEvent E -info {...}) ----------
const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^-+/, "")] = process.argv[i + 1];

const log = (...m) => console.error("[waterreminder]", ...m);

const TICK_MS = 66;          // ~15 fps for refill / alert animations
const IDLE_EVERY = 2;        // idle waves at ~7.5 fps (every 2nd tick)
const REFILL_MS = 1600;
const UNDO_MS = 800;         // let go after this long -> undo the last drink
const RESET_MS = 3000;       // still held at this point -> reset today's count
const FLASH_MS = 400;
const DEFAULTS = { interval: 60, goal: 8, sound: true };

// ---------- sound (synthesised in sound.js, played via PipeWire/Pulse/ALSA) ----------
function playSound(kind, players = ["/usr/bin/pw-play", "/usr/bin/paplay", "/usr/bin/aplay"]) {
  const bin = players.find((p) => fs.existsSync(p));
  if (!bin) return;
  try {
    const file = SOUNDS[kind] || SOUNDS.alert;
    if (!fs.existsSync(file)) writeSounds();
    const child = spawn(bin, bin.endsWith("aplay") ? ["-q", file] : [file], { stdio: "ignore", detached: true });
    child.on("error", () => playSound(kind, players.slice(players.indexOf(bin) + 1)));
    child.unref();
  } catch (e) { log("sound:", e.message); }
}

// ---------- per-key state ----------
const dayKey = (ms = Date.now()) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const num = (v, def, min, max) => {
  const n = Number(v);
  return Number.isFinite(n) ? Math.max(min, Math.min(max, Math.round(n))) : def;
};

class Reminder {
  constructor(context, action, settings = {}) {
    this.context = context;
    this.action = action;
    this.lastSvg = "";
    this.refillAt = 0;     // ms when the refill animation started
    this.refillFrom = 0;
    this.pressAt = 0;      // ms the key went down (0 = not held)
    this.holdFired = false; // the long hold already reset the day; ignore the key-up
    this.flashAt = 0;
    this.alerted = false;
    this.load(settings);
    this.rollDay();
    // Already empty when the key appears (e.g. OpenDeck restart): no sound, just the alert.
    this.alerted = this.frac() <= 0;
  }

  load(s) {
    this.interval = num(s.interval, DEFAULTS.interval, 1, 600);
    this.goal = num(s.goal, DEFAULTS.goal, 1, 40);
    this.sound = s.sound === undefined ? DEFAULTS.sound : !!s.sound;
    this.lastDrank = Number(s.lastDrank) || Date.now();
    this.prevDrank = Number(s.prevDrank) || 0;
    this.count = Number(s.count) || 0;
    this.countDay = s.countDay || dayKey();
  }

  settings() {
    return {
      interval: this.interval, goal: this.goal, sound: this.sound,
      lastDrank: this.lastDrank, prevDrank: this.prevDrank, count: this.count, countDay: this.countDay,
    };
  }

  save() {
    send({ event: "setSettings", context: this.context, payload: this.settings() });
    send({ event: "sendToPropertyInspector", action: this.action, context: this.context, payload: { type: "state", settings: this.settings() } });
  }

  rollDay() {
    const today = dayKey();
    if (this.countDay !== today) { this.countDay = today; this.count = 0; }
  }

  remaining(now = Date.now()) { return this.interval * 60 - (now - this.lastDrank) / 1000; }
  frac(now = Date.now()) { return Math.max(0, Math.min(1, this.remaining(now) / (this.interval * 60))); }

  drink() {
    const now = Date.now();
    if (now - this.refillAt < 500) return; // ignore double taps
    this.rollDay();
    this.refillFrom = this.frac(now);
    this.refillAt = now;
    this.prevDrank = this.lastDrank;
    this.lastDrank = now;
    this.count += 1;
    this.alerted = false;
    if (this.sound) playSound("drink");
    this.save();
  }

  resetToday() {
    this.count = 0;
    this.prevDrank = 0;
    this.countDay = dayKey();
    this.save();
  }

  undo() {
    if (!this.prevDrank) return;
    this.rollDay();
    this.lastDrank = this.prevDrank;
    this.prevDrank = 0;
    this.count = Math.max(0, this.count - 1);
    this.refillAt = 0;
    this.alerted = this.frac() <= 0;
    this.save();
    this.render(true);
  }

  state(now) {
    this.rollDay();
    const base = { count: this.count, goal: this.goal };
    if (this.pressAt && !this.holdFired) {
      base.hold = { ms: now - this.pressAt, undoMs: UNDO_MS, resetMs: RESET_MS, canUndo: !!this.prevDrank };
    }
    if (this.flashAt && now - this.flashAt < FLASH_MS) base.flash = 1 - (now - this.flashAt) / FLASH_MS;
    if (this.refillAt && now - this.refillAt < REFILL_MS) {
      return { ...base, mode: "refill", from: this.refillFrom, progress: (now - this.refillAt) / REFILL_MS };
    }
    const remaining = this.remaining(now);
    if (remaining <= 0) {
      if (!this.alerted) {
        this.alerted = true;
        // Only chirp when we cross zero live, not when catching up after a long sleep.
        if (this.sound && remaining > -10) playSound("alert");
      }
      return { ...base, mode: "alert" };
    }
    return { ...base, mode: "idle", frac: this.frac(now), remaining };
  }

  render(force = false, tick = 0) {
    const now = Date.now();
    // A long hold resets the day while the key is still down.
    if (this.pressAt && !this.holdFired && now - this.pressAt >= RESET_MS) {
      this.holdFired = true;
      this.resetToday();
      this.flashAt = now;
    }
    const st = this.state(now);
    if (!force && st.mode === "idle" && !st.hold && !st.flash && tick % IDLE_EVERY) return;
    const svg = renderKey(st, now / 1000);
    if (!force && svg === this.lastSvg) return;
    this.lastSvg = svg;
    send({ event: "setImage", context: this.context, payload: { image: "data:image/svg+xml;base64," + Buffer.from(svg).toString("base64"), target: 0, state: 0 } });
  }
}

// ---------- Stream Deck SDK v2 protocol ----------
let ws = null;
const keys = new Map(); // context -> Reminder

function send(obj) {
  if (ws && ws.readyState === 1) ws.send(JSON.stringify(obj));
}

function handle(msg) {
  const { event, context, payload = {} } = msg;
  const k = keys.get(context);
  switch (event) {
    case "willAppear": {
      const r = new Reminder(context, msg.action, payload.settings || {});
      keys.set(context, r);
      // Text lives in the image; keep the OpenDeck title empty so nothing overlaps it.
      send({ event: "setTitle", context, payload: { title: "", target: 0, state: 0 } });
      r.save();
      r.render(true);
      break;
    }
    case "willDisappear":
      keys.delete(context); // a hold in progress is dropped with it
      break;
    case "keyDown":
      if (k) { k.pressAt = Date.now(); k.holdFired = false; }
      break;
    case "keyUp": {
      if (!k) break;
      const held = k.pressAt ? Date.now() - k.pressAt : 0;
      const fired = k.holdFired;
      k.pressAt = 0;
      k.holdFired = false;
      if (fired) { k.render(true); break; } // the long hold already reset the day
      if (held >= UNDO_MS) { if (k.prevDrank) k.flashAt = Date.now(); k.undo(); k.render(true); }
      else k.drink();
      break;
    }
    case "didReceiveSettings":
      // Only accept the user-facing options; counters are owned by the plugin.
      if (k && payload.settings) {
        const s = payload.settings;
        k.load({ ...k.settings(), interval: s.interval ?? k.interval, goal: s.goal ?? k.goal, sound: s.sound ?? k.sound });
      }
      break;
    case "propertyInspectorDidAppear":
      if (k) send({ event: "sendToPropertyInspector", action: k.action, context, payload: { type: "state", settings: k.settings() } });
      break;
    case "sendToPlugin": {
      if (!k) break;
      const p = payload || {};
      if (p.type === "config") {
        k.load({ ...k.settings(), interval: p.interval, goal: p.goal, sound: p.sound });
        if (k.frac() > 0) k.alerted = false;
      } else if (p.type === "resetCount") {
        k.resetToday();
      } else if (p.type === "testSound") {
        playSound(p.kind === "drink" ? "drink" : "alert");
        break;
      }
      k.save();
      k.render(true);
      break;
    }
    default:
      break;
  }
}

function connect() {
  if (!args.port || !args.pluginUUID || !args.registerEvent) {
    console.error("waterreminder: missing -port / -pluginUUID / -registerEvent");
    process.exit(1);
  }
  try { writeSounds(); } catch (e) { log("sound file:", e.message); }
  ws = new WebSocket(`ws://127.0.0.1:${args.port}`);
  ws.addEventListener("open", () => {
    ws.send(JSON.stringify({ event: args.registerEvent, uuid: args.pluginUUID }));
    log("registered", args.pluginUUID);
    let tick = 0;
    setInterval(() => {
      tick++;
      for (const k of keys.values()) {
        try { k.render(false, tick); } catch (e) { log("render:", e.message); }
      }
    }, TICK_MS);
  });
  ws.addEventListener("message", (e) => {
    let msg;
    try { msg = JSON.parse(e.data); } catch { return; }
    try { handle(msg); } catch (err) { log(err); }
  });
  ws.addEventListener("close", () => process.exit(0)); // OpenDeck owns our lifetime
  ws.addEventListener("error", () => {});
}

if (require.main === module) connect();

module.exports = { Reminder };
