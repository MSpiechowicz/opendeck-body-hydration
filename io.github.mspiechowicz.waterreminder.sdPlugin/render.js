// Frame renderer for the water reminder key (144x144 SVG). Pure functions: the same
// (state, t) always gives the same frame, so the plugin just calls renderKey() on a timer.
//
// state = {
//   mode:      "idle" | "refill" | "alert",
//   frac:      0..1 water left (idle/alert),
//   from:      0..1 level the refill animation starts at,
//   progress:  0..1 refill animation progress,
//   remaining: seconds until the glass is empty,
//   count:     glasses today, goal: daily goal,
//   hold:      { ms, undoMs, resetMs, canUndo } while the key is held (optional),
//   flash:     0..1 white flash after an undo / reset (optional),
// }

const BG = "#0d1117";
const BLUE = "#4cc2ff";
const AMBER = "#ffb020";
const RED = "#ff5252";
const GREEN = "#3ddc84";
const TEXT = "#e8eaed";
const MUTED = "#9aa0a6";

// Glass geometry (open top, tapered, rounded bottom corners).
const GLASS = "M37,22 L46,99 Q47,104 52,104 L92,104 Q97,104 98,99 L107,22";
const CAVITY = "M39.5,20 L48.4,98.5 Q49.2,101.6 52.5,101.6 L91.5,101.6 Q94.8,101.6 95.6,98.5 L104.5,20 Z";
const Y_FULL = 37;
const Y_EMPTY = 100;

const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const lerp = (a, b, k) => a + (b - a) * k;
const easeOutCubic = (k) => 1 - Math.pow(1 - k, 3);
const easeInOut = (k) => (k < 0.5 ? 2 * k * k : 1 - Math.pow(-2 * k + 2, 2) / 2);
const f1 = (n) => (Math.round(n * 10) / 10).toString();

const levelY = (frac) => lerp(Y_EMPTY, Y_FULL, clamp(frac, 0, 1));

function waveLine(y0, amp, wavelength, phase) {
  let d = "";
  for (let x = 30; x <= 114; x += 3) {
    const y = y0 + amp * Math.sin((x / wavelength) * Math.PI * 2 + phase);
    d += (d ? " L" : "M") + x + "," + f1(y);
  }
  return d;
}
const wavePath = (y0, amp, wavelength, phase) => waveLine(y0, amp, wavelength, phase) + " L114,112 L30,112 Z";

// Teardrop with its tip at the top, centred on (cx, cy), radius r of the round part.
function drop(cx, cy, r, fill, extra = "") {
  const k = r;
  return `<path transform="translate(${f1(cx)},${f1(cy)}) scale(${f1(k)})" d="M0,-1.7 C0.35,-1.05 1,-0.45 1,0.15 A1,1 0 1 1 -1,0.15 C-1,-0.45 -0.35,-1.05 0,-1.7 Z" fill="${fill}" ${extra}/>`;
}

function water(surfaceY, t, amp) {
  const back = wavePath(surfaceY - 1, amp * 0.8, 46, -t * 2.6 + 1.7);
  const front = wavePath(surfaceY + 1, amp, 38, t * 3.2);
  return `<g clip-path="url(#cav)">` +
    `<path d="${back}" fill="#1e6fd9" fill-opacity="0.65"/>` +
    `<path d="${front}" fill="url(#wg)"/>` +
    // Soft shine along the surface of the front wave.
    `<path d="${waveLine(surfaceY + 1, amp, 38, t * 3.2)}" fill="none" stroke="#bfeaff" stroke-opacity="0.55" stroke-width="1.6" stroke-linejoin="round"/>` +
    `</g>`;
}

function glass(stroke) {
  return `<path d="${CAVITY}" fill="#ffffff" fill-opacity="0.04"/>` +
    `<path d="${GLASS}" fill="none" stroke="${stroke}" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>`;
}

function defs() {
  return `<defs>` +
    `<clipPath id="cav"><path d="${CAVITY}"/></clipPath>` +
    `<linearGradient id="wg" x1="0" y1="0" x2="0" y2="1">` +
    `<stop offset="0" stop-color="#6fd3ff"/><stop offset="1" stop-color="#1565d8"/></linearGradient>` +
    `</defs>`;
}

function frame(inner, border, borderOpacity = 0.9, fillOpacity = 0.1) {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">` +
    defs() +
    `<rect width="144" height="144" rx="10" fill="${BG}"/>` +
    `<rect x="9" y="9" width="126" height="126" rx="14" fill="${border}" fill-opacity="${f1(fillOpacity * 100) / 100}" stroke="${border}" stroke-opacity="${f1(borderOpacity * 100) / 100}" stroke-width="3"/>` +
    inner + `</svg>`;
}

function fmtRemaining(sec) {
  sec = Math.max(0, Math.ceil(sec));
  if (sec < 60) return `${sec}s`;
  // Round up to whole minutes first, then pick the format, so 60 minutes is always
  // "1h00m" (never "60m") and the text does not change format mid-countdown.
  const min = Math.ceil(sec / 60);
  if (min < 60) return `${min}m`;
  return `${Math.floor(min / 60)}h${String(min % 60).padStart(2, "0")}m`;
}

function footer(main, mainColor, count, goal) {
  const done = goal > 0 && count >= goal;
  // One fixed size in every state, so the text never jumps. Sized for the widest
  // footer possible ("10h00m 40/40": 600 min interval, goal 40), which is 114 px wide.
  return `<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-weight="bold">` +
    `<tspan fill="${mainColor}" font-size="19">${main}</tspan>` +
    `<tspan fill="${done ? GREEN : MUTED}" font-size="13" dx="6">${count}/${goal}</tspan>` +
    `</text>`;
}

function renderIdle(s, t) {
  const frac = clamp(s.frac, 0, 1);
  const accent = frac > 0.25 ? BLUE : AMBER;
  const y = levelY(frac);
  // Waves calm down as the glass empties.
  const amp = 1.6 + frac * 1.4;
  const inner = water(y, t, amp) + glass(TEXT) +
    footer(fmtRemaining(s.remaining), frac > 0.25 ? TEXT : AMBER, s.count, s.goal);
  return frame(inner, accent);
}

// Refill: a thin, gently wavy stream falls into the centre of the glass. It is drawn
// over the back wave and under the front wave, so it ends at the surface. The surface
// bulges and ripples where it lands as part of the wave line itself (sampled polyline
// with an offset), so nothing flat floats on top of the water.
function surfacePts(y0, amp, wl, ph, off) {
  const pts = [];
  for (let x = 30; x <= 114; x += 2) pts.push([x, y0 + amp * Math.sin((x / wl) * Math.PI * 2 + ph) + (off ? off(x) : 0)]);
  return pts;
}
const ptsLine = (pts) => pts.map(([x, y], i) => (i ? "L" : "M") + x + "," + f1(y)).join(" ");
const ptsArea = (pts) => ptsLine(pts) + " L114,112 L30,112 Z";
const CX = 72; // glass centre
function streamPath(x, y0, y1, t, wig, yRef = y0) {
  let d = "";
  for (let y = y0; y <= y1 + 0.01; y += 3) {
    const k = clamp((y - yRef) / 30, 0, 1); // wiggle grows as it falls
    d += (d ? " L" : "M") + f1(x + wig * k * Math.sin(y * 0.16 - t * 14)) + "," + f1(Math.min(y, y1));
  }
  return d;
}
function renderRefill(s, t) {
  const p = clamp(s.progress, 0, 1);
  // 0..0.75 pour + rise, 0.75..1 settle.
  const y = levelY(lerp(s.from, 1, easeOutCubic(clamp(p / 0.75, 0, 1))));
  const on = 1 - clamp((p - 0.6) / 0.2, 0, 1);       // stream strength
  const settle = 1 - clamp((p - 0.15) / 0.85, 0, 1);
  const off = (x) => {
    const d = Math.abs(x - CX);
    const bump = -2.2 * on * Math.exp(-(d * d) / 40);  // water pushed up around the impact
    const ring = 2.2 * (0.3 + 0.7 * on) * settle * Math.exp(-d / 20) * Math.sin(d * 0.4 - t * 13);
    return bump - ring;
  };
  const amp = 1.6 + settle * 1.2;
  const back = surfacePts(y - 1, amp * 0.8, 46, -t * 2.6 + 1.7, off);
  const front = surfacePts(y + 1, amp, 38, t * 3.2, off);
  let stream = "", under = "";
  if (p < 0.8) {
    const w = 3.8 * on + 1.2;
    const top = p > 0.65 ? lerp(13, y, (p - 0.65) / 0.15) : 13;
    const sy = y + 4; // ends just below the surface, the front wave covers the end
    stream = `<path d="${streamPath(CX, top, sy, t, 0.7)}" fill="none" stroke="#8fdcff" stroke-width="${f1(w)}" stroke-linecap="round" stroke-linejoin="round"/>`;
  }
  const waterSvg = `<g clip-path="url(#cav)">` +
    `<path d="${ptsArea(back)}" fill="#1e6fd9" fill-opacity="0.65"/>` +
    `</g>` + stream + `<g clip-path="url(#cav)">` +
    `<path d="${ptsArea(front)}" fill="url(#wg)"/>` + under +
    `<path d="${ptsLine(front)}" fill="none" stroke="#bfeaff" stroke-opacity="0.55" stroke-width="1.6" stroke-linejoin="round"/>` +
    `</g>`;
  // "+1" floats up and fades out.
  const k = clamp((p - 0.1) / 0.9, 0, 1);
  const plus = `<text x="121" y="${f1(lerp(50, 30, easeOutCubic(k)))}" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="17" fill="${GREEN}" fill-opacity="${f1(1 - easeInOut(k))}">+1</text>`;
  const inner = waterSvg + glass(TEXT) + plus + footer("Nice!", GREEN, s.count, s.goal);
  return frame(inner, p < 0.9 ? GREEN : BLUE, 0.9, 0.1 + 0.25 * (1 - p));
}

function renderAlert(s, t) {
  const pulse = (Math.sin(t * Math.PI * 2 * 1.2) + 1) / 2; // 0..1, ~1.2 Hz
  // Glass wobbles in short bursts, pivoting on its base.
  const burst = (t % 2) < 0.6 ? Math.sin(t * Math.PI * 2 * 5) * 6 * (1 - (t % 2) / 0.6) : 0;

  // A drip falls from the top into the empty glass, every 1.4 s.
  const dp = (t % 1.4) / 1.4;
  let drip = "";
  if (dp < 0.6) {
    const k = dp / 0.6;
    drip = drop(72, lerp(16, 92, k * k), 5, "url(#wg)");
  } else {
    const k = (dp - 0.6) / 0.4;
    drip = `<ellipse cx="72" cy="99" rx="${f1(4 + k * 16)}" ry="${f1(1 + k * 2.5)}" fill="none" stroke="#8fdcff" stroke-width="1.5" stroke-opacity="${f1(1 - k)}"/>`;
  }

  const body = `<g transform="rotate(${f1(burst)} 72 104)">` + water(Y_EMPTY - 1, t, 0.8) + glass(TEXT) + `</g>`;
  const inner = body + drip +
    `<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="19" fill="${RED}" fill-opacity="${f1(0.65 + pulse * 0.35)}">DRINK!</text>`;
  return frame(inner, RED, 0.5 + pulse * 0.5, 0.08 + pulse * 0.22);
}

// Arc clockwise from the top, 0..1 of a full circle.
function ringArc(cx, cy, r, k) {
  k = clamp(k, 0, 1);
  if (k >= 0.999) return `M${cx},${cy - r} A${r},${r} 0 1 1 ${cx - 0.01},${cy - r}`;
  const a = k * Math.PI * 2;
  return `M${cx},${cy - r} A${r},${r} 0 ${k > 0.5 ? 1 : 0} 1 ${f1(cx + r * Math.sin(a))},${f1(cy - r * Math.cos(a))}`;
}

// Hold feedback, drawn over every mode while the key is held:
//   0 .. undoMs        a white ring fills: let go now -> undo the last drink ("-1")
//   undoMs .. resetMs  an amber ring fills: keep holding -> reset today's count to 0
// hold = { ms, undoMs, resetMs, canUndo }; flash = 0..1 white flash after an action.
const TILE = `x="9" y="9" width="126" height="126" rx="14"`;
function holdOverlay(hold, flash) {
  let o = "";
  if (hold) {
    const { ms, undoMs, resetMs, canUndo } = hold;
    const stage2 = ms >= undoMs;
    const cx = 72, cy = 58, r = 27;
    const c = stage2 ? AMBER : canUndo ? "#ffffff" : MUTED;
    const k = stage2 ? (ms - undoMs) / (resetMs - undoMs) : ms / undoMs;
    const ring =
      `<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="#ffffff" stroke-opacity="0.15" stroke-width="6"/>` +
      `<path d="${ringArc(cx, cy, r, Math.max(0.01, k))}" fill="none" stroke="${c}" stroke-width="6" stroke-linecap="round"/>`;
    const icon = stage2
      ? `<text x="${cx}" y="${cy + 10}" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="28" fill="${AMBER}">↺</text>`
      : `<text x="${cx}" y="${cy + 8}" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="22" fill="${c}">−1</text>`;
    const line1 = stage2 ? ["Reset today", AMBER] : canUndo ? ["Undo drink", "#ffffff"] : ["Nothing to undo", MUTED];
    const line2 = stage2 ? (canUndo ? "let go to undo instead" : "") : "keep holding: reset";
    // Nothing shows for a normal press: the overlay fades in from 200 ms on.
    const vis = clamp((ms - 200) / 150, 0, 1);
    if (vis > 0) {
      o += `<rect ${TILE} fill="${BG}" fill-opacity="${f1(94 * vis) / 100}"/>` +
        `<g opacity="${f1(vis * 100) / 100}">` + ring + icon +
        `<text x="72" y="112" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="${line1[0].length > 12 ? 13 : 15}" fill="${line1[1]}">${line1[0]}</text>` +
        (line2 ? `<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-size="10" fill="${MUTED}">${line2}</text>` : "") +
        `</g>`;
    }
  }
  if (flash > 0) o += `<rect ${TILE} fill="#ffffff" fill-opacity="${f1(flash * 35) / 100}"/>`;
  return o;
}

function renderKey(state, t) {
  const svg = state.mode === "refill" ? renderRefill(state, t) : state.mode === "alert" ? renderAlert(state, t) : renderIdle(state, t);
  if (!state.hold && !(state.flash > 0)) return svg;
  return svg.slice(0, svg.lastIndexOf("</svg>")) + holdOverlay(state.hold, state.flash || 0) + "</svg>";
}

// Static artwork for manifest icons (plugin list / action list / default key image).
function renderIcon(variant = "key") {
  const y = levelY(0.62);
  const inner = water(y, 0.9, 2.6) + glass(TEXT);
  // Same text as a fresh key with the default 60 min interval, so nothing changes when
  // the plugin takes over from the static image.
  if (variant === "key") return frame(inner + footer(fmtRemaining(60 * 60), TEXT, 0, 8), BLUE);
  // List icons: no footer text, glass centred vertically.
  return frame(`<g transform="translate(0,10)">${inner}</g>`, BLUE);
}

module.exports = { renderKey, renderIcon, fmtRemaining };
