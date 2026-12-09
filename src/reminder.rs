//! Per-key state: the timer, today's count and the press / hold gestures. Methods
//! never talk to OpenDeck themselves; they return the effects to send (`Fx`), so the
//! state can sit behind a plain mutex that is never held across an await.

use serde_json::{Map, Value, json};

use crate::render::{self, Hold, KeyState, Mode, js_round};
use crate::sound::Sound;

pub const UNDO_MS: f64 = 800.0; // let go after this long -> undo the last drink
pub const RESET_MS: f64 = 3000.0; // still held at this point -> reset today's count
pub const IDLE_EVERY: u64 = 2; // idle waves at ~7.5 fps (every 2nd tick)
const REFILL_MS: f64 = 1600.0;
const FLASH_MS: f64 = 400.0;
const DEFAULT_INTERVAL: i64 = 60;
const DEFAULT_GOAL: i64 = 8;

/// Something to send to OpenDeck (or play) after the state changed.
#[derive(Debug, PartialEq)]
pub enum Fx {
	SetSettings(Value),
	ToInspector(Value),
	Image(String),
	Play(Sound),
}

pub fn now_ms() -> f64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_millis() as f64)
		.unwrap_or(0.0)
}

/// Local calendar day, "YYYY-MM-DD".
pub fn day_key(ms: f64) -> String {
	use chrono::{Local, TimeZone};
	match Local.timestamp_millis_opt(ms as i64) {
		chrono::LocalResult::Single(d) | chrono::LocalResult::Ambiguous(d, _) => d.format("%Y-%m-%d").to_string(),
		chrono::LocalResult::None => String::new(),
	}
}

/// JavaScript's `Number(v)` for settings values (missing -> NaN).
fn to_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => *b as u8 as f64,
		Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
		Some(Value::String(s)) => {
			let s = s.trim();
			if s.is_empty() { 0.0 } else { s.parse().unwrap_or(f64::NAN) }
		}
		Some(_) => f64::NAN,
	}
}

fn truthy(v: &Value) -> bool {
	match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
		Value::String(s) => !s.is_empty(),
		_ => true,
	}
}

fn clamp_int(v: Option<&Value>, def: i64, min: i64, max: i64) -> i64 {
	let n = to_number(v);
	if n.is_finite() { (js_round(n) as i64).clamp(min, max) } else { def }
}

/// `Number(v) || fallback`
fn number_or(v: Option<&Value>, fallback: f64) -> f64 {
	let n = to_number(v);
	if n == 0.0 || n.is_nan() { fallback } else { n }
}

/// The settings the panel can change; the counters stay with the plugin.
const OPTIONS: [&str; 5] = ["interval", "goal", "sound", "drink", "juice"];

pub struct Reminder {
	interval: i64, // minutes
	goal: i64,
	sound: bool,
	drink: String,
	juice: String, // #rrggbb, used when drink is "juice"
	last_drank: f64, // ms
	prev_drank: f64, // ms, 0 = nothing to undo
	count: i64,
	count_day: String,

	last_svg: String,
	refill_at: f64, // ms when the refill animation started
	refill_from: f64,
	press_at: f64,    // ms the key went down (0 = not held)
	hold_fired: bool, // the long hold already reset the day; ignore the key-up
	flash_at: f64,
	alerted: bool,
}

impl Reminder {
	pub fn new(settings: &Value) -> Self {
		let mut r = Self {
			interval: DEFAULT_INTERVAL,
			goal: DEFAULT_GOAL,
			sound: true,
			drink: "water".into(),
			juice: render::DEFAULT_JUICE.into(),
			last_drank: 0.0,
			prev_drank: 0.0,
			count: 0,
			count_day: String::new(),
			last_svg: String::new(),
			refill_at: 0.0,
			refill_from: 0.0,
			press_at: 0.0,
			hold_fired: false,
			flash_at: 0.0,
			alerted: false,
		};
		r.load(settings.as_object().cloned().unwrap_or_default());
		r.roll_day();
		// Already empty when the key appears (e.g. OpenDeck restart): no sound, just the alert.
		r.alerted = r.frac(now_ms()) <= 0.0;
		r
	}

	fn load(&mut self, s: Map<String, Value>) {
		self.interval = clamp_int(s.get("interval"), DEFAULT_INTERVAL, 1, 600);
		self.goal = clamp_int(s.get("goal"), DEFAULT_GOAL, 1, 40);
		self.sound = s.get("sound").is_none_or(truthy);
		self.drink = match s.get("drink").and_then(Value::as_str) {
			Some(d) if render::DRINKS.iter().any(|(id, _)| *id == d) => d.into(),
			_ => "water".into(),
		};
		self.juice = match s.get("juice").and_then(Value::as_str) {
			Some(c) if render::is_hex_colour(c) => c.to_ascii_lowercase(),
			_ => render::DEFAULT_JUICE.into(),
		};
		self.last_drank = number_or(s.get("lastDrank"), now_ms());
		self.prev_drank = number_or(s.get("prevDrank"), 0.0);
		self.count = number_or(s.get("count"), 0.0) as i64;
		self.count_day = match s.get("countDay") {
			Some(Value::String(d)) if !d.is_empty() => d.clone(),
			_ => day_key(now_ms()),
		};
	}

	pub fn settings(&self) -> Map<String, Value> {
		let Value::Object(m) = json!({
			"interval": self.interval, "goal": self.goal, "sound": self.sound, "drink": self.drink, "juice": self.juice,
			"lastDrank": self.last_drank as i64, "prevDrank": self.prev_drank as i64,
			"count": self.count, "countDay": self.count_day,
		}) else {
			unreachable!()
		};
		m
	}

	pub fn inspector_state(&self) -> Fx {
		Fx::ToInspector(json!({ "type": "state", "settings": self.settings() }))
	}

	/// The drink tiles for the settings panel, drawn by the key renderer itself, plus the
	/// juice colours. Sent when the panel opens and when the juice colour changes.
	pub fn inspector_drinks(&self) -> Fx {
		let drinks: Vec<Value> = render::DRINKS
			.iter()
			.map(|(id, label)| {
				let d = render::Drink::by_id(id, &self.juice);
				json!({ "id": id, "label": label, "accent": d.accent, "svg": render::render_drink_tile(&d) })
			})
			.collect();
		let juices: Vec<Value> = render::JUICES.iter().map(|(name, c)| json!({ "name": name, "color": c })).collect();
		Fx::ToInspector(json!({ "type": "drinks", "drinks": drinks, "juices": juices }))
	}

	pub fn save(&self) -> Vec<Fx> {
		vec![Fx::SetSettings(Value::Object(self.settings())), self.inspector_state()]
	}

	fn roll_day(&mut self) {
		let today = day_key(now_ms());
		if self.count_day != today {
			self.count_day = today;
			self.count = 0;
		}
	}

	fn remaining(&self, now: f64) -> f64 {
		self.interval as f64 * 60.0 - (now - self.last_drank) / 1000.0
	}

	fn frac(&self, now: f64) -> f64 {
		(self.remaining(now) / (self.interval as f64 * 60.0)).clamp(0.0, 1.0)
	}

	pub fn drink(&mut self) -> Vec<Fx> {
		let now = now_ms();
		if now - self.refill_at < 500.0 {
			return vec![]; // ignore double taps
		}
		self.roll_day();
		self.refill_from = self.frac(now);
		self.refill_at = now;
		self.prev_drank = self.last_drank;
		self.last_drank = now;
		self.count += 1;
		self.alerted = false;
		let mut fx = Vec::new();
		if self.sound {
			fx.push(Fx::Play(Sound::Drink));
		}
		fx.extend(self.save());
		fx
	}

	pub fn reset_today(&mut self) -> Vec<Fx> {
		self.count = 0;
		self.prev_drank = 0.0;
		self.count_day = day_key(now_ms());
		self.save()
	}

	fn undo(&mut self) -> Vec<Fx> {
		if self.prev_drank == 0.0 {
			return vec![];
		}
		self.roll_day();
		self.last_drank = self.prev_drank;
		self.prev_drank = 0.0;
		self.count = (self.count - 1).max(0);
		self.refill_at = 0.0;
		self.alerted = self.frac(now_ms()) <= 0.0;
		let mut fx = self.save();
		fx.extend(self.render(true, 0));
		fx
	}

	pub fn key_down(&mut self) {
		self.press_at = now_ms();
		self.hold_fired = false;
	}

	pub fn key_up(&mut self) -> Vec<Fx> {
		let held = if self.press_at > 0.0 { now_ms() - self.press_at } else { 0.0 };
		let fired = self.hold_fired;
		self.press_at = 0.0;
		self.hold_fired = false;
		if fired {
			return self.render(true, 0); // the long hold already reset the day
		}
		if held >= UNDO_MS {
			if self.prev_drank != 0.0 {
				self.flash_at = now_ms();
			}
			let mut fx = self.undo();
			fx.extend(self.render(true, 0));
			fx
		} else {
			self.drink()
		}
	}

	/// The user-facing options from the property inspector; counters stay with the plugin.
	/// The drink and juice keep their current values when the payload leaves them out.
	pub fn apply_options(&mut self, opts: &Value) {
		let mut s = self.settings();
		for key in OPTIONS {
			match opts.get(key) {
				Some(v) => s.insert(key.into(), v.clone()),
				None if key == "drink" || key == "juice" => None,
				None => s.remove(key),
			};
		}
		self.load(s);
	}

	/// didReceiveSettings: only the options that are set, keep the rest.
	pub fn receive_settings(&mut self, settings: &Value) {
		let pick = |key: &str, current: Value| match settings.get(key) {
			Some(v) if !v.is_null() => v.clone(),
			_ => current,
		};
		let current = self.settings();
		let opts: Map<String, Value> = OPTIONS.iter().map(|k| (k.to_string(), pick(k, current[*k].clone()))).collect();
		self.apply_options(&Value::Object(opts));
	}

	/// After the options changed: a glass that is no longer empty may alert again.
	pub fn rearm(&mut self) {
		if self.frac(now_ms()) > 0.0 {
			self.alerted = false;
		}
	}

	fn state(&mut self, now: f64, fx: &mut Vec<Fx>) -> KeyState {
		self.roll_day();
		let mut s = KeyState::new(Mode::Idle, self.count, self.goal);
		s.drink = render::Drink::by_id(&self.drink, &self.juice);
		if self.press_at > 0.0 && !self.hold_fired {
			s.hold = Some(Hold {
				ms: now - self.press_at,
				undo_ms: UNDO_MS,
				reset_ms: RESET_MS,
				can_undo: self.prev_drank != 0.0,
			});
		}
		if self.flash_at > 0.0 && now - self.flash_at < FLASH_MS {
			s.flash = 1.0 - (now - self.flash_at) / FLASH_MS;
		}
		if self.refill_at > 0.0 && now - self.refill_at < REFILL_MS {
			s.mode = Mode::Refill;
			s.from = self.refill_from;
			s.progress = (now - self.refill_at) / REFILL_MS;
			return s;
		}
		let remaining = self.remaining(now);
		if remaining <= 0.0 {
			if !self.alerted {
				self.alerted = true;
				// Only chirp when we cross zero live, not when catching up after a long sleep.
				if self.sound && remaining > -10.0 {
					fx.push(Fx::Play(Sound::Alert));
				}
			}
			s.mode = Mode::Alert;
			return s;
		}
		s.frac = self.frac(now);
		s.remaining = remaining;
		s
	}

	/// Draws the key if it changed. `tick` counts timer ticks; idle frames skip every other one.
	pub fn render(&mut self, force: bool, tick: u64) -> Vec<Fx> {
		let now = now_ms();
		let mut fx = Vec::new();
		// A long hold resets the day while the key is still down.
		if self.press_at > 0.0 && !self.hold_fired && now - self.press_at >= RESET_MS {
			self.hold_fired = true;
			fx.extend(self.reset_today());
			self.flash_at = now;
		}
		let st = self.state(now, &mut fx);
		if !force && st.mode == Mode::Idle && st.hold.is_none() && st.flash <= 0.0 && !tick.is_multiple_of(IDLE_EVERY) {
			return fx;
		}
		let svg = render::render_key(&st, now / 1000.0);
		if !force && svg == self.last_svg {
			return fx;
		}
		fx.push(Fx::Image(format!("data:image/svg+xml;base64,{}", base64(svg.as_bytes()))));
		self.last_svg = svg;
		fx
	}
}

fn base64(data: &[u8]) -> String {
	const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
	for c in data.chunks(3) {
		let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
		out.push(T[(n >> 18) as usize & 63] as char);
		out.push(T[(n >> 12) as usize & 63] as char);
		out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
		out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn base64_matches_reference() {
		assert_eq!(base64(b""), "");
		assert_eq!(base64(b"f"), "Zg==");
		assert_eq!(base64(b"fo"), "Zm8=");
		assert_eq!(base64(b"foo"), "Zm9v");
		assert_eq!(base64("↺".as_bytes()), "4oa6");
	}

	#[test]
	fn loads_and_clamps_settings() {
		let r = Reminder::new(&json!({ "interval": "90", "goal": 99, "sound": 0, "count": 3, "countDay": day_key(now_ms()) }));
		assert_eq!((r.interval, r.goal, r.sound, r.count), (90, 40, false, 3));
		let r = Reminder::new(&json!({ "interval": null }));
		assert_eq!(r.interval, 1); // Number(null) is 0, clamped like the JS version
		let r = Reminder::new(&Value::Null);
		assert_eq!((r.interval, r.goal, r.sound, r.count), (60, 8, true, 0));
	}

	#[test]
	fn drink_and_juice_settings() {
		let r = Reminder::new(&json!({}));
		assert_eq!((r.drink.as_str(), r.juice.as_str()), ("water", "#ffa726"));
		let mut r = Reminder::new(&json!({ "drink": "beer", "juice": "#9B59D0" }));
		assert_eq!((r.drink.as_str(), r.juice.as_str()), ("beer", "#9b59d0"));
		// Unknown drinks and bad colours fall back; options without them keep them.
		r.apply_options(&json!({ "interval": 30, "goal": 8, "sound": true }));
		assert_eq!(r.drink, "beer");
		r.apply_options(&json!({ "interval": 30, "goal": 8, "sound": true, "drink": "absinthe", "juice": "red" }));
		assert_eq!((r.drink.as_str(), r.juice.as_str()), ("water", "#ffa726"));
		assert_eq!(r.settings()["drink"], "water");
	}

	#[test]
	fn options_keep_counters() {
		let mut r = Reminder::new(&json!({ "count": 2, "countDay": day_key(now_ms()) }));
		r.receive_settings(&json!({ "interval": 30, "count": 9 }));
		assert_eq!((r.interval, r.goal, r.count), (30, 8, 2));
		r.apply_options(&json!({ "interval": 15, "sound": false }));
		assert_eq!((r.interval, r.goal, r.sound), (15, 8, false));
	}

	#[test]
	fn press_drinks_and_hold_undoes() {
		let mut r = Reminder::new(&json!({ "count": 0, "countDay": day_key(now_ms()), "sound": false }));
		r.key_down();
		let fx = r.key_up();
		assert_eq!(r.count, 1);
		assert!(matches!(fx[0], Fx::SetSettings(_)));
		r.key_down();
		r.press_at -= UNDO_MS + 10.0; // pretend it was held
		let fx = r.key_up();
		assert_eq!(r.count, 0);
		assert!(fx.iter().any(|f| matches!(f, Fx::Image(_))));
	}

	#[test]
	fn long_hold_resets_while_held() {
		let mut r = Reminder::new(&json!({ "count": 5, "countDay": day_key(now_ms()), "sound": false }));
		r.key_down();
		r.press_at -= RESET_MS + 10.0;
		let fx = r.render(false, 1);
		assert_eq!(r.count, 0);
		assert!(fx.iter().any(|f| matches!(f, Fx::SetSettings(_))));
		r.key_up();
		assert_eq!(r.count, 0); // the key-up after a reset does not count as a drink
	}

	#[test]
	fn empty_glass_alerts_once() {
		let mut r = Reminder::new(&json!({ "interval": 1, "countDay": day_key(now_ms()) }));
		r.last_drank = now_ms() - 61_000.0 + 5.0; // crosses zero within the next few ms
		r.alerted = false;
		std::thread::sleep(std::time::Duration::from_millis(10));
		let fx = r.render(false, 0);
		assert!(fx.contains(&Fx::Play(Sound::Alert)));
		let fx = r.render(false, 0);
		assert!(!fx.contains(&Fx::Play(Sound::Alert)));
	}
}
