//! Frame renderer for the Body Hydration key (144x144 SVG). Pure functions: the same
//! (state, t) always gives the same frame, so the plugin just calls `render_key` on a timer.

use std::f64::consts::PI;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
	Idle,
	Refill,
	Alert,
}

/// Feedback while the key is held: `ms` held so far, undo / reset thresholds.
#[derive(Clone, Copy, Debug)]
pub struct Hold {
	pub ms: f64,
	pub undo_ms: f64,
	pub reset_ms: f64,
	pub can_undo: bool,
}

#[derive(Clone, Debug)]
pub struct KeyState {
	pub mode: Mode,
	/// 0..1 water left (idle)
	pub frac: f64,
	/// 0..1 level the refill animation starts at
	pub from: f64,
	/// 0..1 refill animation progress
	pub progress: f64,
	/// seconds until the glass is empty
	pub remaining: f64,
	pub count: i64,
	pub goal: i64,
	pub hold: Option<Hold>,
	/// 0..1 white flash after an undo / reset (0 = none)
	pub flash: f64,
	pub drink: Drink,
}

impl KeyState {
	pub fn new(mode: Mode, count: i64, goal: i64) -> Self {
		Self { mode, frac: 0.0, from: 0.0, progress: 0.0, remaining: 0.0, count, goal, hold: None, flash: 0.0, drink: Drink::water() }
	}
}

// ---------- drinks ----------

/// The drinks the key can show, as (id, label) for the settings panel.
pub const DRINKS: [(&str, &str); 8] =
	[("water", "Water"), ("juice", "Juice"), ("cola", "Cola"), ("beer", "Beer"), ("tea", "Tea"), ("coffee", "Coffee"), ("milk", "Milk"), ("lemonade", "Lemonade")];

/// Juice colours offered in the panel (any #rrggbb works).
pub const JUICES: [(&str, &str); 8] = [
	("Orange", "#ffa726"),
	("Apple", "#f2c94c"),
	("Cherry", "#e8304f"),
	("Grape", "#9b59d0"),
	("Pineapple", "#ffe066"),
	("Carrot", "#ff7a2e"),
	("Tomato", "#e53935"),
	("Multivitamin", "#ff9e40"),
];
pub const DEFAULT_JUICE: &str = "#ffa726";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topping {
	None,
	/// thin tan line of fizz on the surface (cola)
	Fizz,
	/// thick white head with bubbles (beer)
	Head,
	/// light brown layer (coffee)
	Crema,
}

/// How a drink is painted: the liquid gradient, the back wave, the surface shine, the
/// pouring stream, the key border, and what floats in or on it.
#[derive(Clone, Debug)]
pub struct Drink {
	pub top: String,
	pub bot: String,
	pub back: String,
	pub shine: String,
	pub stream: String,
	pub accent: String,
	pub bubbles: bool,
	pub pulp: bool,
	pub topping: Topping,
	/// lemon wedge on the rim, ice cubes and a lemon wheel in the drink
	pub garnish: bool,
}

impl Drink {
	pub fn water() -> Drink {
		Drink::new(["#6fd3ff", "#1565d8", "#1e6fd9", "#bfeaff", "#8fdcff", BLUE])
	}

	fn new(c: [&str; 6]) -> Drink {
		let [top, bot, back, shine, stream, accent] = c.map(String::from);
		Drink { top, bot, back, shine, stream, accent, bubbles: false, pulp: false, topping: Topping::None, garnish: false }
	}

	/// The drink with this id (unknown ids are water); `juice` is the juice colour.
	pub fn by_id(id: &str, juice: &str) -> Drink {
		let mut d = match id {
			"juice" => {
				let c = if is_hex_colour(juice) { juice } else { DEFAULT_JUICE };
				let mut d = Drink::new([&shade(c, "#ffffff", 0.35), &shade(c, "#000000", 0.3), &shade(c, "#000000", 0.15), &shade(c, "#ffffff", 0.7), &shade(c, "#ffffff", 0.4), c]);
				d.pulp = true;
				d
			}
			"cola" => Drink::new(["#7a3a1c", "#240b04", "#4a1a0a", "#c98a5e", "#8a4524", "#c0703f"]),
			"beer" => Drink::new(["#ffd34d", "#df8c0c", "#d98a10", "#fff2b8", "#ffd34d", "#ffc23d"]),
			"tea" => Drink::new(["#e0a050", "#8f4a10", "#a85c1c", "#ffe0b0", "#d9954a", "#e39b4a"]),
			"coffee" => Drink::new(["#9a6440", "#3a1f12", "#5c3520", "#e8c39e", "#7a4a2c", "#c08457"]),
			"milk" => Drink::new(["#ffffff", "#dcd6ca", "#cfc8ba", "#ffffff", "#f4f1ea", "#e8e4dc"]),
			"lemonade" => Drink::new(["#fff7b0", "#e8cf3a", "#d9c03a", "#fffbe0", "#fff3a0", "#f5e050"]),
			_ => return Drink::water(),
		};
		match id {
			"cola" => (d.bubbles, d.topping) = (true, Topping::Fizz),
			"beer" => (d.bubbles, d.topping) = (true, Topping::Head),
			"coffee" => d.topping = Topping::Crema,
			"lemonade" => (d.bubbles, d.garnish) = (true, true),
			_ => {}
		}
		d
	}
}

pub fn is_hex_colour(s: &str) -> bool {
	s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// `hex` moved towards `to` by k (0..1).
fn shade(hex: &str, to: &str, k: f64) -> String {
	let ch = |h: &str, i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64;
	let c = |i: usize| js_round(ch(hex, i) * (1.0 - k) + ch(to, i) * k) as u8;
	format!("#{:02x}{:02x}{:02x}", c(1), c(3), c(5))
}

const BG: &str = "#0d1117";
const BLUE: &str = "#4cc2ff";
const AMBER: &str = "#ffb020";
const RED: &str = "#ff5252";
const GREEN: &str = "#3ddc84";
const TEXT: &str = "#e8eaed";
const MUTED: &str = "#9aa0a6";

// Glass geometry (open top, tapered, rounded bottom corners).
const GLASS: &str = "M37,22 L46,99 Q47,104 52,104 L92,104 Q97,104 98,99 L107,22";
const CAVITY: &str = "M39.5,20 L48.4,98.5 Q49.2,101.6 52.5,101.6 L91.5,101.6 Q94.8,101.6 95.6,98.5 L104.5,20 Z";
const Y_FULL: f64 = 37.0;
const Y_EMPTY: f64 = 100.0;

fn clamp(v: f64, a: f64, b: f64) -> f64 {
	a.max(b.min(v))
}
fn lerp(a: f64, b: f64, k: f64) -> f64 {
	a + (b - a) * k
}
fn ease_out_cubic(k: f64) -> f64 {
	1.0 - (1.0 - k).powf(3.0)
}
fn ease_in_out(k: f64) -> f64 {
	if k < 0.5 { 2.0 * k * k } else { 1.0 - (-2.0 * k + 2.0).powf(2.0) / 2.0 }
}

/// Rounds half up (towards +inf), like JavaScript's Math.round.
pub fn js_round(x: f64) -> f64 {
	let f = x.floor();
	if x - f >= 0.5 { f + 1.0 } else { f }
}

/// Formats a number the way JavaScript prints it (shortest form, no "-0").
pub fn num(n: f64) -> String {
	if n == 0.0 { "0".into() } else { format!("{n}") }
}

/// One decimal place, as text.
fn f1(n: f64) -> String {
	num(js_round(n * 10.0) / 10.0)
}

/// A 0..1 opacity rounded to three decimals (f1 of a percentage).
fn pct(n: f64) -> String {
	num((js_round(n * 100.0 * 10.0) / 10.0) / 100.0)
}

fn level_y(frac: f64) -> f64 {
	lerp(Y_EMPTY, Y_FULL, clamp(frac, 0.0, 1.0))
}

fn wave_line(y0: f64, amp: f64, wavelength: f64, phase: f64) -> String {
	let mut d = String::new();
	let mut x = 30;
	while x <= 114 {
		let y = y0 + amp * ((x as f64 / wavelength) * PI * 2.0 + phase).sin();
		let _ = write!(d, "{}{},{}", if d.is_empty() { "M" } else { " L" }, x, f1(y));
		x += 3;
	}
	d
}

fn wave_path(y0: f64, amp: f64, wavelength: f64, phase: f64) -> String {
	wave_line(y0, amp, wavelength, phase) + " L114,112 L30,112 Z"
}

/// Teardrop with its tip at the top, centred on (cx, cy), radius r of the round part.
fn drop(cx: f64, cy: f64, r: f64, fill: &str) -> String {
	format!(
		r#"<path transform="translate({},{}) scale({})" d="M0,-1.7 C0.35,-1.05 1,-0.45 1,0.15 A1,1 0 1 1 -1,0.15 C-1,-0.45 -0.35,-1.05 0,-1.7 Z" fill="{fill}" />"#,
		f1(cx),
		f1(cy),
		f1(r)
	)
}

fn water(surface_y: f64, t: f64, amp: f64, d: &Drink) -> String {
	let back = wave_path(surface_y - 1.0, amp * 0.8, 46.0, -t * 2.6 + 1.7);
	let front = wave_path(surface_y + 1.0, amp, 38.0, t * 3.2);
	format!(
		concat!(
			r#"<g clip-path="url(#cav)">"#,
			r#"<path d="{}" fill="{}" fill-opacity="0.65"/>"#,
			r#"<path d="{}" fill="url(#wg)"/>"#,
			"{}",
			// Soft shine along the surface of the front wave.
			r#"<path d="{}" fill="none" stroke="{}" stroke-opacity="0.55" stroke-width="1.6" stroke-linejoin="round"/>"#,
			"{}</g>"
		),
		back,
		d.back,
		front,
		inside(surface_y, t, d),
		wave_line(surface_y + 1.0, amp, 38.0, t * 3.2),
		d.shine,
		topping(surface_y, t, amp, d)
	)
}

/// Floats in the drink, under the surface line: rising bubbles, pulp, ice and a lemon wheel.
fn inside(y: f64, t: f64, d: &Drink) -> String {
	let mut o = String::new();
	let floor = 99.0;
	if d.pulp {
		for (bx, by) in [(57.0, 84.0), (68.0, 76.0), (79.0, 90.0), (88.0, 80.0), (63.0, 95.0), (74.0, 70.0), (84.0, 96.0), (52.0, 74.0)] {
			if by > y + 4.0 {
				let _ = write!(
					o,
					r##"<ellipse cx="{bx}" cy="{by}" rx="1.8" ry="0.9" fill="#ffffff" fill-opacity="0.35" transform="rotate({} {bx} {by})"/>"##,
					(bx as i64 * 7) % 60 - 30
				);
			}
		}
	}
	if d.garnish {
		for (cx, dy, rot) in [(60.0, 7.0, 14.0), (82.0, 10.0, -10.0)] {
			if y + dy + 8.0 < floor {
				let cy = y + dy;
				let _ = write!(
					o,
					r##"<rect x="{}" y="{}" width="14" height="14" rx="3" fill="#ffffff" fill-opacity="0.55" stroke="#ffffff" stroke-opacity="0.7" stroke-width="1" transform="rotate({rot} {cx} {})"/>"##,
					num(cx - 7.0),
					f1(cy - 7.0),
					f1(cy)
				);
			}
		}
		let wy = (y + 26.0).min(88.0);
		if wy - 9.0 > y {
			let _ = write!(o, r#"<g transform="translate(70 {})">{}</g>"#, f1(wy), citrus(9.5, true));
		}
	}
	if d.bubbles {
		// Each bubble rises from the bottom to the surface and starts again.
		for (i, (bx, r, speed)) in [(58.0, 1.6, 9.0), (66.0, 1.2, 12.0), (80.0, 1.8, 8.0), (86.0, 1.3, 11.0), (62.0, 1.0, 14.0), (75.0, 1.4, 10.0), (90.0, 1.1, 13.0), (54.0, 1.2, 9.5)].into_iter().enumerate() {
			let span = floor - (y + 5.0);
			if span < 6.0 {
				break;
			}
			let by = floor - (t * speed + i as f64 * 7.3).rem_euclid(span);
			let _ = write!(
				o,
				r##"<circle cx="{bx}" cy="{}" r="{r}" fill="none" stroke="#ffffff" stroke-opacity="0.6" stroke-width="0.9"/>"##,
				f1(by)
			);
		}
	}
	o
}

/// What sits on the surface: beer head, cola fizz line, coffee crema.
fn topping(y: f64, t: f64, amp: f64, d: &Drink) -> String {
	let pts = |y0: f64, a: f64, wl: f64, ph: f64| -> Vec<(i32, f64)> {
		(0..).map(|i| 30 + i * 3).take_while(|&x| x <= 114).map(|x| (x, y0 + a * ((x as f64 / wl) * PI * 2.0 + ph).sin())).collect()
	};
	let top = pts(y + 1.0, amp, 38.0, t * 3.2);
	let poly = |upper: &[(i32, f64)], lower: &[(i32, f64)]| {
		let mut p = String::new();
		for (x, yy) in upper.iter().chain(lower.iter().rev()) {
			let _ = write!(p, "{}{x},{}", if p.is_empty() { "" } else { " " }, f1(*yy));
		}
		p
	};
	match d.topping {
		Topping::None => String::new(),
		Topping::Fizz => {
			let line: Vec<(i32, f64)> = top.iter().map(|&(x, yy)| (x, yy - 1.2)).collect();
			format!(r##"<polyline points="{}" fill="none" stroke="#d9b48c" stroke-width="2.6" stroke-opacity="0.8"/>"##, poly(&line, &[]))
		}
		Topping::Crema => {
			let up: Vec<(i32, f64)> = top.iter().map(|&(x, yy)| (x, yy - 1.0)).collect();
			let down: Vec<(i32, f64)> = top.iter().map(|&(x, yy)| (x, yy + 4.5)).collect();
			format!(r##"<polygon points="{}" fill="#c99a6a"/>"##, poly(&up, &down))
		}
		Topping::Head => {
			let up: Vec<(i32, f64)> = pts(y + 1.0, amp * 1.3, 22.0, t * 2.1).into_iter().map(|(x, yy)| (x, yy - 9.0)).collect();
			let down: Vec<(i32, f64)> = top.iter().map(|&(x, yy)| (x, yy + 2.0)).collect();
			let mut o = format!(r##"<polygon points="{}" fill="#fffaf0"/>"##, poly(&up, &down));
			for (&(x, yy), r) in up.iter().skip(2).step_by(4).zip([3.2, 2.6, 3.6, 2.8, 3.0, 2.4, 3.4]) {
				let _ = write!(o, r##"<circle cx="{x}" cy="{}" r="{r}" fill="#ffffff"/>"##, f1(yy - 4.5));
			}
			o
		}
	}
}

/// A citrus slice centred on 0,0 (a whole wheel, or the half cut for the rim): rind,
/// pith and wedge-shaped segments.
fn citrus(r: f64, full: bool) -> String {
	let (n, span, a0) = if full { (8, PI * 2.0, 0.0) } else { (4, PI, -PI) };
	let shape = |rr: f64, fill: &str| {
		if full {
			format!(r#"<circle r="{}" fill="{fill}"/>"#, f1(rr))
		} else {
			format!(r#"<path d="M{},0 A{},{} 0 0 1 {},0 Z" fill="{fill}"/>"#, f1(-rr), f1(rr), f1(rr), f1(rr))
		}
	};
	let mut o = shape(r, "#e8c31c") + &shape(r - 1.8, "#fffbe0");
	let (ri, gap) = (r - 3.2, 0.13);
	for k in 0..n {
		let b0 = a0 + span * k as f64 / n as f64 + gap;
		let b1 = a0 + span * (k + 1) as f64 / n as f64 - gap;
		let m = (b0 + b1) / 2.0;
		let _ = write!(
			o,
			r##"<path d="M{},{} L{},{} A{},{} 0 0 1 {},{} Z" fill="#f7df52"/>"##,
			f1(1.1 * m.cos()),
			f1(1.1 * m.sin()),
			f1(ri * b0.cos()),
			f1(ri * b0.sin()),
			f1(ri),
			f1(ri),
			f1(ri * b1.cos()),
			f1(ri * b1.sin())
		);
	}
	o
}

/// The lemon wedge on the left rim. Drawn before the glass and clipped to outside it, so
/// the glass hides the part behind it, like a real garnish.
fn rim_wedge(d: &Drink) -> String {
	if !d.garnish {
		return String::new();
	}
	format!(
		r#"<clipPath id="outside"><path clip-rule="evenodd" d="M0,0 H144 V144 H0 Z {CAVITY}"/></clipPath><g clip-path="url(#outside)"><g transform="translate(40 29) rotate(-48)">{}</g></g>"#,
		citrus(17.5, false)
	)
}

fn glass(stroke: &str) -> String {
	format!(
		r##"<path d="{CAVITY}" fill="#ffffff" fill-opacity="0.04"/><path d="{GLASS}" fill="none" stroke="{stroke}" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>"##
	)
}

fn defs(d: &Drink) -> String {
	format!(
		r#"<defs><clipPath id="cav"><path d="{CAVITY}"/></clipPath><linearGradient id="wg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"#,
		d.top, d.bot
	)
}

fn frame(d: &Drink, inner: &str, border: &str, border_opacity: f64, fill_opacity: f64) -> String {
	format!(
		r#"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">{}<rect width="144" height="144" rx="10" fill="{BG}"/><rect x="9" y="9" width="126" height="126" rx="14" fill="{border}" fill-opacity="{}" stroke="{border}" stroke-opacity="{}" stroke-width="3"/>{inner}</svg>"#,
		defs(d),
		pct(fill_opacity),
		pct(border_opacity)
	)
}

pub fn fmt_remaining(sec: f64) -> String {
	let sec = sec.ceil().max(0.0) as i64;
	if sec < 60 {
		return format!("{sec}s");
	}
	// Round up to whole minutes first, then pick the format, so 60 minutes is always
	// "1h00m" (never "60m") and the text does not change format mid-countdown.
	let min = (sec + 59) / 60;
	if min < 60 {
		return format!("{min}m");
	}
	format!("{}h{:02}m", min / 60, min % 60)
}

fn footer(main: &str, main_color: &str, count: i64, goal: i64) -> String {
	let done = goal > 0 && count >= goal;
	// One fixed size in every state, so the text never jumps. Sized for the widest
	// footer possible ("10h00m 40/40": 600 min interval, goal 40), which is 114 px wide.
	format!(
		r#"<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-weight="bold"><tspan fill="{main_color}" font-size="19">{main}</tspan><tspan fill="{}" font-size="13" dx="6">{count}/{goal}</tspan></text>"#,
		if done { GREEN } else { MUTED }
	)
}

fn render_idle(s: &KeyState, t: f64) -> String {
	let frac = clamp(s.frac, 0.0, 1.0);
	let d = &s.drink;
	let accent = if frac > 0.25 { d.accent.as_str() } else { AMBER };
	let y = level_y(frac);
	// Waves calm down as the glass empties.
	let amp = 1.6 + frac * 1.4;
	let inner = water(y, t, amp, d)
		+ &rim_wedge(d)
		+ &glass(TEXT)
		+ &footer(&fmt_remaining(s.remaining), if frac > 0.25 { TEXT } else { AMBER }, s.count, s.goal);
	frame(d, &inner, accent, 0.9, 0.1)
}

// Refill: a thin, gently wavy stream falls into the centre of the glass. It is drawn
// over the back wave and under the front wave, so it ends at the surface. The surface
// bulges and ripples where it lands as part of the wave line itself (sampled polyline
// with an offset), so nothing flat floats on top of the water.
fn surface_pts(y0: f64, amp: f64, wl: f64, ph: f64, off: &dyn Fn(f64) -> f64) -> Vec<(i32, f64)> {
	(0..)
		.map(|i| 30 + i * 2)
		.take_while(|&x| x <= 114)
		.map(|x| {
			let xf = x as f64;
			(x, y0 + amp * ((xf / wl) * PI * 2.0 + ph).sin() + off(xf))
		})
		.collect()
}

fn pts_line(pts: &[(i32, f64)]) -> String {
	let mut d = String::new();
	for (i, (x, y)) in pts.iter().enumerate() {
		if i > 0 {
			d.push(' ');
		}
		let _ = write!(d, "{}{},{}", if i > 0 { "L" } else { "M" }, x, f1(*y));
	}
	d
}

fn pts_area(pts: &[(i32, f64)]) -> String {
	pts_line(pts) + " L114,112 L30,112 Z"
}

const CX: f64 = 72.0; // glass centre

fn stream_path(x: f64, y0: f64, y1: f64, t: f64, wig: f64, y_ref: f64) -> String {
	let mut d = String::new();
	let mut y = y0;
	while y <= y1 + 0.01 {
		let k = clamp((y - y_ref) / 30.0, 0.0, 1.0); // wiggle grows as it falls
		let _ = write!(
			d,
			"{}{},{}",
			if d.is_empty() { "M" } else { " L" },
			f1(x + wig * k * (y * 0.16 - t * 14.0).sin()),
			f1(y.min(y1))
		);
		y += 3.0;
	}
	d
}

fn render_refill(s: &KeyState, t: f64) -> String {
	let d = &s.drink;
	let p = clamp(s.progress, 0.0, 1.0);
	// 0..0.75 pour + rise, 0.75..1 settle.
	let y = level_y(lerp(s.from, 1.0, ease_out_cubic(clamp(p / 0.75, 0.0, 1.0))));
	let on = 1.0 - clamp((p - 0.6) / 0.2, 0.0, 1.0); // stream strength
	let settle = 1.0 - clamp((p - 0.15) / 0.85, 0.0, 1.0);
	let off = |x: f64| {
		let d = (x - CX).abs();
		let bump = -2.2 * on * (-(d * d) / 40.0).exp(); // water pushed up around the impact
		let ring = 2.2 * (0.3 + 0.7 * on) * settle * (-d / 20.0).exp() * (d * 0.4 - t * 13.0).sin();
		bump - ring
	};
	let amp = 1.6 + settle * 1.2;
	let back = surface_pts(y - 1.0, amp * 0.8, 46.0, -t * 2.6 + 1.7, &off);
	let front = surface_pts(y + 1.0, amp, 38.0, t * 3.2, &off);
	let mut stream = String::new();
	if p < 0.8 {
		let w = 3.8 * on + 1.2;
		let top = if p > 0.65 { lerp(13.0, y, (p - 0.65) / 0.15) } else { 13.0 };
		let sy = y + 4.0; // ends just below the surface, the front wave covers the end
		stream = format!(
			r#"<path d="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
			stream_path(CX, top, sy, t, 0.7, top),
			d.stream,
			f1(w)
		);
	}
	let water_svg = format!(
		concat!(
			r#"<g clip-path="url(#cav)">"#,
			r#"<path d="{}" fill="{}" fill-opacity="0.65"/>"#,
			"</g>{}",
			r#"<g clip-path="url(#cav)">"#,
			r#"<path d="{}" fill="url(#wg)"/>{}"#,
			r#"<path d="{}" fill="none" stroke="{}" stroke-opacity="0.55" stroke-width="1.6" stroke-linejoin="round"/>"#,
			"</g>"
		),
		pts_area(&back),
		d.back,
		stream,
		pts_area(&front),
		inside(y, t, &Drink { pulp: false, garnish: false, ..d.clone() }),
		pts_line(&front),
		d.shine
	);
	// "+1" floats up and fades out.
	let k = clamp((p - 0.1) / 0.9, 0.0, 1.0);
	let plus = format!(
		r#"<text x="121" y="{}" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="17" fill="{GREEN}" fill-opacity="{}">+1</text>"#,
		f1(lerp(50.0, 30.0, ease_out_cubic(k))),
		f1(1.0 - ease_in_out(k))
	);
	let inner = water_svg + &rim_wedge(d) + &glass(TEXT) + &plus + &footer("Nice!", GREEN, s.count, s.goal);
	frame(d, &inner, if p < 0.9 { GREEN } else { &d.accent }, 0.9, 0.1 + 0.25 * (1.0 - p))
}

fn render_alert(t: f64, d: &Drink) -> String {
	let pulse = ((t * PI * 2.0 * 1.2).sin() + 1.0) / 2.0; // 0..1, ~1.2 Hz
	// Glass wobbles in short bursts, pivoting on its base.
	let tm = t % 2.0;
	let burst = if tm < 0.6 { (t * PI * 2.0 * 5.0).sin() * 6.0 * (1.0 - tm / 0.6) } else { 0.0 };

	// A drip falls from the top into the empty glass, every 1.4 s.
	let dp = (t % 1.4) / 1.4;
	let drip = if dp < 0.6 {
		let k = dp / 0.6;
		drop(72.0, lerp(16.0, 92.0, k * k), 5.0, "url(#wg)")
	} else {
		let k = (dp - 0.6) / 0.4;
		format!(
			r#"<ellipse cx="72" cy="99" rx="{}" ry="{}" fill="none" stroke="{}" stroke-width="1.5" stroke-opacity="{}"/>"#,
			f1(4.0 + k * 16.0),
			f1(1.0 + k * 2.5),
			d.stream,
			f1(1.0 - k)
		)
	};

	let body = format!(
		r#"<g transform="rotate({} 72 104)">{}{}</g>"#,
		f1(burst),
		water(Y_EMPTY - 1.0, t, 0.8, &Drink { bubbles: false, garnish: false, pulp: false, topping: Topping::None, ..d.clone() }),
		glass(TEXT)
	);
	let inner = format!(
		r#"{body}{drip}<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="19" fill="{RED}" fill-opacity="{}">DRINK!</text>"#,
		f1(0.65 + pulse * 0.35)
	);
	frame(d, &inner, RED, 0.5 + pulse * 0.5, 0.08 + pulse * 0.22)
}

/// Arc clockwise from the top, 0..1 of a full circle.
fn ring_arc(cx: f64, cy: f64, r: f64, k: f64) -> String {
	let k = clamp(k, 0.0, 1.0);
	if k >= 0.999 {
		return format!("M{},{} A{},{} 0 1 1 {},{}", num(cx), num(cy - r), num(r), num(r), num(cx - 0.01), num(cy - r));
	}
	let a = k * PI * 2.0;
	format!(
		"M{},{} A{},{} 0 {} 1 {},{}",
		num(cx),
		num(cy - r),
		num(r),
		num(r),
		if k > 0.5 { 1 } else { 0 },
		f1(cx + r * a.sin()),
		f1(cy - r * a.cos())
	)
}

const TILE: &str = r#"x="9" y="9" width="126" height="126" rx="14""#;

// Hold feedback, drawn over every mode while the key is held:
//   0 .. undo_ms         a white ring fills: let go now -> undo the last drink ("-1")
//   undo_ms .. reset_ms  an amber ring fills: keep holding -> reset today's count to 0
fn hold_overlay(hold: Option<&Hold>, flash: f64) -> String {
	let mut o = String::new();
	if let Some(h) = hold {
		let stage2 = h.ms >= h.undo_ms;
		let (cx, cy, r) = (72.0, 58.0, 27.0);
		let c = if stage2 {
			AMBER
		} else if h.can_undo {
			"#ffffff"
		} else {
			MUTED
		};
		let k = if stage2 { (h.ms - h.undo_ms) / (h.reset_ms - h.undo_ms) } else { h.ms / h.undo_ms };
		let ring = format!(
			r##"<circle cx="{}" cy="{}" r="{}" fill="none" stroke="#ffffff" stroke-opacity="0.15" stroke-width="6"/><path d="{}" fill="none" stroke="{c}" stroke-width="6" stroke-linecap="round"/>"##,
			num(cx),
			num(cy),
			num(r),
			ring_arc(cx, cy, r, k.max(0.01))
		);
		let icon = if stage2 {
			format!(
				r#"<text x="{}" y="{}" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="28" fill="{AMBER}">↺</text>"#,
				num(cx),
				num(cy + 10.0)
			)
		} else {
			format!(
				r#"<text x="{}" y="{}" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="22" fill="{c}">−1</text>"#,
				num(cx),
				num(cy + 8.0)
			)
		};
		let (line1, line1_color) = if stage2 {
			("Reset today", AMBER)
		} else if h.can_undo {
			("Undo drink", "#ffffff")
		} else {
			("Nothing to undo", MUTED)
		};
		let line2 = if stage2 {
			if h.can_undo { "let go to undo instead" } else { "" }
		} else {
			"keep holding: reset"
		};
		// Nothing shows for a normal press: the overlay fades in from 200 ms on.
		let vis = clamp((h.ms - 200.0) / 150.0, 0.0, 1.0);
		if vis > 0.0 {
			let _ = write!(
				o,
				r#"<rect {TILE} fill="{BG}" fill-opacity="{}"/><g opacity="{}">{ring}{icon}<text x="72" y="112" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="{}" fill="{line1_color}">{line1}</text>"#,
				num(js_round(94.0 * vis * 10.0) / 10.0 / 100.0),
				num(js_round(vis * 100.0 * 10.0) / 10.0 / 100.0),
				if line1.chars().count() > 12 { 13 } else { 15 }
			);
			if !line2.is_empty() {
				let _ = write!(
					o,
					r#"<text x="72" y="127" text-anchor="middle" font-family="sans-serif" font-size="10" fill="{MUTED}">{line2}</text>"#
				);
			}
			o.push_str("</g>");
		}
	}
	if flash > 0.0 {
		let _ = write!(o, r##"<rect {TILE} fill="#ffffff" fill-opacity="{}"/>"##, num(js_round(flash * 35.0 * 10.0) / 10.0 / 100.0));
	}
	o
}

pub fn render_key(s: &KeyState, t: f64) -> String {
	let svg = match s.mode {
		Mode::Refill => render_refill(s, t),
		Mode::Alert => render_alert(t, &s.drink),
		Mode::Idle => render_idle(s, t),
	};
	if s.hold.is_none() && s.flash <= 0.0 {
		return svg;
	}
	let end = svg.rfind("</svg>").unwrap_or(svg.len());
	format!("{}{}</svg>", &svg[..end], hold_overlay(s.hold.as_ref(), s.flash))
}

/// Static artwork for manifest icons (plugin list / action list / default key image).
pub fn render_icon(key: bool) -> String {
	let y = level_y(0.62);
	let d = Drink::water();
	let inner = water(y, 0.9, 2.6, &d) + &glass(TEXT);
	// Same text as a fresh key with the default 60 min interval, so nothing changes when
	// the plugin takes over from the static image.
	if key {
		return frame(&d, &(inner + &footer(&fmt_remaining(60.0 * 60.0), TEXT, 0, 8)), BLUE, 0.9, 0.1);
	}
	// List icons: no footer text, glass centred vertically.
	frame(&d, &format!(r#"<g transform="translate(0,10)">{inner}</g>"#), BLUE, 0.9, 0.1)
}

/// A drink tile for the settings panel: the glass 62 % full, no text.
pub fn render_drink_tile(d: &Drink) -> String {
	let y = level_y(0.62);
	let inner = water(y, 0.9, 2.6, d) + &rim_wedge(d) + &glass(TEXT);
	frame(d, &format!(r#"<g transform="translate(0,10)">{inner}</g>"#), &d.accent, 0.9, 0.1)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn formats_like_javascript() {
		assert_eq!(f1(-0.04), "0");
		assert_eq!(f1(37.0), "37");
		assert_eq!(f1(2.25), "2.3");
		assert_eq!(f1(-2.25), "-2.2");
		assert_eq!(pct(0.1), "0.1");
		assert_eq!(num(71.99), "71.99");
	}

	#[test]
	fn drinks_paint_the_key() {
		let mut s = KeyState::new(Mode::Idle, 3, 8);
		s.frac = 0.6;
		s.remaining = 600.0;
		let water = render_key(&s, 0.5);
		assert!(water.contains("#6fd3ff") && water.contains(BLUE));
		s.drink = Drink::by_id("juice", "#9b59d0");
		let grape = render_key(&s, 0.5);
		assert!(grape.contains(r##"stroke="#9b59d0""##) && !grape.contains("#6fd3ff"), "{grape}");
		s.drink = Drink::by_id("lemonade", "");
		assert!(render_key(&s, 0.5).contains(r#"clip-path="url(#outside)""#));
		assert_eq!(Drink::by_id("nope", "").top, Drink::water().top);
	}

	#[test]
	fn remaining_text() {
		assert_eq!(fmt_remaining(30.2), "31s");
		assert_eq!(fmt_remaining(59.5), "1m");
		assert_eq!(fmt_remaining(3540.0), "59m");
		assert_eq!(fmt_remaining(3541.0), "1h00m");
		assert_eq!(fmt_remaining(3600.0), "1h00m");
		assert_eq!(fmt_remaining(36000.0), "10h00m");
		assert_eq!(fmt_remaining(-5.0), "0s");
	}
}
