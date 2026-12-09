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
  if (sec >= 3600) {
    const h = Math.floor(sec / 3600);
    const m = Math.floor((sec % 3600) / 60);
    return `${h}h${String(m).padStart(2, "0")}`;
  }
  if (sec >= 60) return `${Math.ceil(sec / 60)}m`;
  return `${sec}s`;
}

function footer(main, mainColor, count, goal) {
  const done = goal > 0 && count >= goal;
  return `<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-weight="bold">` +
    `<tspan fill="${mainColor}" font-size="20">${main}</tspan>` +
    `<tspan fill="${done ? GREEN : MUTED}" font-size="14" dx="7">${count}/${goal}</tspan>` +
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

function renderRefill(s, t) {
  const p = clamp(s.progress, 0, 1);
  // 0..0.75 pour + rise, 0.75..1 settle.
  const rise = easeOutCubic(clamp(p / 0.75, 0, 1));
  const frac = lerp(s.from, 1, rise);
  const y = levelY(frac);
  const turbulence = 1 - clamp((p - 0.15) / 0.85, 0, 1);
  const amp = 2.8 + turbulence * 4;

  // The stream starts inside the tile border, is drawn BEHIND the water (so it vanishes
  // into it instead of ending in a visible tip) and gets a foam ripple where it lands.
  let pour = "", foam = "";
  if (p < 0.8) {
    // Stream narrows as it stops, and its top lets go at the end.
    const w = 8 * (1 - clamp((p - 0.6) / 0.2, 0, 1)) + 1.5;
    const top = p > 0.65 ? lerp(13, y, (p - 0.65) / 0.15) : 13;
    const h = Math.max(0, y + 6 - top);
    pour = `<rect x="${f1(76 - w / 2)}" y="${f1(top)}" width="${f1(w)}" height="${f1(h)}" rx="${f1(w / 2)}" fill="#7fd8ff"/>`;
    const k = (t * 3) % 1;
    foam = `<ellipse cx="76" cy="${f1(y + 1)}" rx="${f1(w * 0.8 + k * 8)}" ry="${f1(1.5 + k * 1.5)}" fill="none" stroke="#e6f7ff" stroke-width="1.4" stroke-opacity="${f1(0.7 * (1 - k) * (1 - clamp((p - 0.6) / 0.2, 0, 1)))}"/>`;
  }

  // Splash droplets fly out of the impact point on short parabolas.
  let splash = "";
  if (p < 0.6) {
    const fade = 1 - p / 0.6;
    for (let i = 0; i < 6; i++) {
      const life = ((t * 2.2 + i / 6) % 1);
      const dir = i % 2 ? 1 : -1;
      const vx = dir * (10 + (i % 3) * 6);
      const vy = -(18 + (i % 3) * 8);
      const x = 76 + vx * life;
      const yy = y + vy * life + 40 * life * life;
      const r = 2.2 * (1 - life) + 0.6;
      splash += `<circle cx="${f1(x)}" cy="${f1(yy)}" r="${f1(r)}" fill="#8fdcff" fill-opacity="${f1((1 - life) * 0.9 * fade)}"/>`;
    }
  }

  // "+1" floats up and fades out.
  const k = clamp((p - 0.1) / 0.9, 0, 1);
  const plus = `<text x="121" y="${f1(lerp(50, 30, easeOutCubic(k)))}" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="17" fill="${GREEN}" fill-opacity="${f1(1 - easeInOut(k))}">+1</text>`;

  const inner = pour + water(y, t, amp) + foam + splash + glass(TEXT) + plus +
    footer("Nice!", GREEN, s.count, s.goal);
  const glow = 0.1 + 0.25 * (1 - p);
  return frame(inner, p < 0.9 ? GREEN : BLUE, 0.9, glow);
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
    `<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="21" fill="${RED}" fill-opacity="${f1(0.65 + pulse * 0.35)}">DRINK!</text>`;
  return frame(inner, RED, 0.5 + pulse * 0.5, 0.08 + pulse * 0.22);
}

function renderKey(state, t) {
  if (state.mode === "refill") return renderRefill(state, t);
  if (state.mode === "alert") return renderAlert(state, t);
  return renderIdle(state, t);
}

// Static artwork for manifest icons (plugin list / action list / default key image).
function renderIcon(variant = "key") {
  const y = levelY(0.62);
  const inner = water(y, 0.9, 2.6) + glass(TEXT);
  if (variant === "key") return frame(inner + footer("60m", TEXT, 0, 8), BLUE);
  // List icons: no footer text, glass centred vertically.
  return frame(`<g transform="translate(0,10)">${inner}</g>`, BLUE);
}

module.exports = { renderKey, renderIcon, fmtRemaining };
