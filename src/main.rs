//! BodyHydration for OpenDeck: an animated glass of water on a deck key that slowly
//! drains over the reminder interval. When it is empty the key turns into a pulsing
//! "DRINK!" alert; press the key after drinking to refill it (+1 to today's count).
//! Hold the key: let go after ~1 s to undo the last drink, or keep holding for 3 s to
//! reset today's count. A ring on the key shows which one will happen.
//!
//! Built on the OpenAction API crate. Frames are SVGs pushed with setImage.

mod render;
mod reminder;
mod sound;

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use openaction::{Action, Instance, OpenActionResult, async_trait, get_instance, run};
use serde_json::Value;

use reminder::{Fx, Reminder};

const TICK: Duration = Duration::from_millis(66); // ~15 fps for refill / alert animations

/// context -> key state. Locked only briefly, never across an await.
static KEYS: LazyLock<Mutex<HashMap<String, Reminder>>> = LazyLock::new(Default::default);

/// Runs `f` on the key's state and returns the effects it asked for.
fn with_key(context: &str, f: impl FnOnce(&mut Reminder) -> Vec<Fx>) -> Vec<Fx> {
	let mut keys = KEYS.lock().unwrap_or_else(|e| e.into_inner());
	keys.get_mut(context).map(f).unwrap_or_default()
}

async fn apply(instance: &Instance, fx: Vec<Fx>) -> OpenActionResult<()> {
	for f in fx {
		match f {
			Fx::SetSettings(v) => instance.set_settings(&v).await?,
			Fx::ToInspector(v) => instance.send_to_property_inspector(v).await?,
			Fx::Image(img) => instance.set_image(Some(img), Some(0)).await?,
			Fx::Play(kind) => sound::play(kind),
		}
	}
	Ok(())
}

struct BodyHydration;

#[async_trait]
impl Action for BodyHydration {
	const UUID: &'static str = "io.github.mspiechowicz.bodyhydration.glass";
	type Settings = Value;

	async fn will_appear(&self, instance: &Instance, settings: &Value) -> OpenActionResult<()> {
		let fx = {
			let mut r = Reminder::new(settings);
			let mut fx = r.save();
			fx.extend(r.render(true, 0));
			KEYS.lock().unwrap_or_else(|e| e.into_inner()).insert(instance.instance_id.clone(), r);
			fx
		};
		// Text lives in the image; keep the OpenDeck title empty so nothing overlaps it.
		instance.set_title(Some(""), Some(0)).await?;
		apply(instance, fx).await
	}

	async fn will_disappear(&self, instance: &Instance, _: &Value) -> OpenActionResult<()> {
		// A hold in progress is dropped with it.
		KEYS.lock().unwrap_or_else(|e| e.into_inner()).remove(&instance.instance_id);
		Ok(())
	}

	async fn key_down(&self, instance: &Instance, _: &Value) -> OpenActionResult<()> {
		with_key(&instance.instance_id, |r| {
			r.key_down();
			vec![]
		});
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, _: &Value) -> OpenActionResult<()> {
		let fx = with_key(&instance.instance_id, Reminder::key_up);
		apply(instance, fx).await
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Value) -> OpenActionResult<()> {
		with_key(&instance.instance_id, |r| {
			r.receive_settings(settings);
			vec![]
		});
		Ok(())
	}

	async fn property_inspector_did_appear(&self, instance: &Instance, _: &Value) -> OpenActionResult<()> {
		let fx = with_key(&instance.instance_id, |r| vec![r.inspector_state(), r.inspector_drinks()]);
		apply(instance, fx).await
	}

	async fn send_to_plugin(&self, instance: &Instance, _: &Value, payload: &Value) -> OpenActionResult<()> {
		let fx = with_key(&instance.instance_id, |r| {
			let mut fx = Vec::new();
			match payload.get("type").and_then(Value::as_str) {
				Some("config") => {
					let juice = r.settings()["juice"].clone();
					r.apply_options(payload);
					r.rearm();
					// The juice tile shows the chosen colour: redraw the tiles when it changes.
					if r.settings()["juice"] != juice {
						fx.push(r.inspector_drinks());
					}
				}
				Some("resetCount") => fx.extend(r.reset_today()),
				Some("testSound") => {
					let kind = if payload.get("kind").and_then(Value::as_str) == Some("drink") {
						sound::Sound::Drink
					} else {
						sound::Sound::Alert
					};
					return vec![Fx::Play(kind)];
				}
				_ => {}
			}
			fx.extend(r.save());
			fx.extend(r.render(true, 0));
			fx
		});
		apply(instance, fx).await
	}
}

/// Redraws every key on a timer: animations, the countdown and the hold ring.
async fn tick_loop() {
	let mut timer = tokio::time::interval(TICK);
	timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
	let mut tick: u64 = 0;
	loop {
		timer.tick().await;
		tick += 1;
		let work: Vec<(String, Vec<Fx>)> = {
			let mut keys = KEYS.lock().unwrap_or_else(|e| e.into_inner());
			keys.iter_mut().map(|(ctx, r)| (ctx.clone(), r.render(false, tick))).filter(|(_, fx)| !fx.is_empty()).collect()
		};
		for (ctx, fx) in work {
			if let Some(instance) = get_instance(ctx).await
				&& let Err(e) = apply(&instance, fx).await
			{
				log::error!("render: {e}");
			}
		}
	}
}

struct StderrLog;
impl log::Log for StderrLog {
	fn enabled(&self, m: &log::Metadata) -> bool {
		m.level() <= log::Level::Warn
	}
	fn log(&self, r: &log::Record) {
		if self.enabled(r.metadata()) {
			eprintln!("[bodyhydration] {}: {}", r.level(), r.args());
		}
	}
	fn flush(&self) {}
}

/// Developer commands, used by tools/ and the tests in tools/; OpenDeck never passes these.
fn dev_command(args: &[String]) -> Option<i32> {
	use std::io::{BufRead, Write};
	let out = &mut std::io::stdout().lock();
	match args.get(1).map(String::as_str)? {
		// Reads JSON lines {"state": {...}, "t": seconds} and prints one SVG per line.
		"--render-key" => {
			for line in std::io::stdin().lock().lines().map_while(Result::ok) {
				let v: Value = serde_json::from_str(&line).unwrap_or_default();
				let svg = render::render_key(&state_from_json(&v["state"]), v["t"].as_f64().unwrap_or(0.0));
				let _ = writeln!(out, "{svg}");
			}
		}
		// The drink tiles and juice colours the settings panel gets, as JSON.
		"--drinks" => {
			let r = reminder::Reminder::new(&serde_json::json!({ "juice": args.get(2).map(String::as_str).unwrap_or(render::DEFAULT_JUICE) }));
			if let reminder::Fx::ToInspector(v) = r.inspector_drinks() {
				let _ = writeln!(out, "{v}");
			}
		}
		"--render-icon" => {
			let _ = writeln!(out, "{}", render::render_icon(args.get(2).map(String::as_str) != Some("list")));
		}
		"--sound" => {
			let wav = if args.get(2).map(String::as_str) == Some("drink") { sound::drink_wav() } else { sound::alert_wav() };
			let _ = out.write_all(&wav);
		}
		_ => return None,
	}
	Some(0)
}

fn state_from_json(v: &Value) -> render::KeyState {
	let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
	let mode = match v["mode"].as_str() {
		Some("refill") => render::Mode::Refill,
		Some("alert") => render::Mode::Alert,
		_ => render::Mode::Idle,
	};
	let mut s = render::KeyState::new(mode, v["count"].as_i64().unwrap_or(0), v["goal"].as_i64().unwrap_or(0));
	s.drink = render::Drink::by_id(v["drink"].as_str().unwrap_or("water"), v["juice"].as_str().unwrap_or(render::DEFAULT_JUICE));
	(s.frac, s.from, s.progress, s.remaining, s.flash) = (f("frac"), f("from"), f("progress"), f("remaining"), f("flash"));
	if let Some(h) = v.get("hold").filter(|h| h.is_object()) {
		s.hold = Some(render::Hold {
			ms: h["ms"].as_f64().unwrap_or(0.0),
			undo_ms: h["undoMs"].as_f64().unwrap_or(reminder::UNDO_MS),
			reset_ms: h["resetMs"].as_f64().unwrap_or(reminder::RESET_MS),
			can_undo: h["canUndo"].as_bool().unwrap_or(false),
		});
	}
	s
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
	let args: Vec<String> = std::env::args().collect();
	if let Some(code) = dev_command(&args) {
		std::process::exit(code);
	}
	let _ = log::set_logger(&StderrLog).map(|()| log::set_max_level(log::LevelFilter::Warn));
	if let Err(e) = sound::write_sounds() {
		log::error!("sound file: {e}");
	}
	openaction::register_action(BodyHydration).await;
	tokio::spawn(tick_loop());
	// OpenDeck owns our lifetime: run() returns when it closes the connection.
	if let Err(e) = run(args).await {
		log::error!("{e}");
		std::process::exit(1);
	}
}
