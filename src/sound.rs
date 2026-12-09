//! Synthesised sound effects (no audio files shipped). Water drops follow the
//! physical "plink" of a bubble: a sine whose pitch glides up quickly while it
//! decays. A small Schroeder reverb adds a room so the sound is not dry.
//!
//!   alert: two drops followed by a soft glass "ting" (the glass is empty)
//!   drink: a short burst of bubbles, like water filling the glass
//!
//! Samples are kept as f32 and the maths is done in f64, so the WAVs come out the
//! same as the earlier JavaScript version (Float32Array buffers).

use std::f64::consts::PI;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::render::js_round;

const RATE: f64 = 48000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
	Alert,
	Drink,
}

/// Deterministic noise so every build of the sound is identical.
fn rng(seed: u32) -> impl FnMut() -> f64 {
	let mut x = seed;
	move || {
		x = x.wrapping_mul(1664525).wrapping_add(1013904223);
		(x as f64 / 4294967296.0) * 2.0 - 1.0
	}
}

fn add(buf: &mut [f32], i: usize, v: f64) {
	buf[i] = (buf[i] as f64 + v) as f32;
}

/// One drop: pitch rises from f0 to f0*rise over about the decay time.
fn drop(buf: &mut [f32], at: f64, f0: f64, rise: f64, decay: f64, vol: f64) {
	let start = (at * RATE).floor() as usize;
	let len = (decay * 7.0 * RATE).floor() as usize;
	let mut phase = 0.0;
	let mut i = 0;
	while i < len && start + i < buf.len() {
		let t = i as f64 / RATE;
		let f = f0 * (1.0 + (rise - 1.0) * (1.0 - (-t / decay).exp()));
		phase += (2.0 * PI * f) / RATE;
		let env = (t / 0.0015).min(1.0) * (-t / decay).exp();
		add(buf, start + i, phase.sin() * env * vol);
		i += 1;
	}
	// Tiny lowpassed "tick" where the drop hits the surface.
	let mut noise = rng((f0 * 7.0).floor() as u32);
	let mut lp = 0.0;
	let mut i = 0;
	while (i as f64) < RATE * 0.004 && start + i < buf.len() {
		lp += (noise() - lp) * 0.25;
		add(buf, start + i, lp * vol * 0.35 * (1.0 - i as f64 / (RATE * 0.004)));
		i += 1;
	}
}

/// Glass tap: a few inharmonic partials with long, soft decay.
fn ting(buf: &mut [f32], at: f64, f: f64, vol: f64) {
	let start = (at * RATE).floor() as usize;
	const PARTIALS: [(f64, f64, f64); 3] = [(1.0, 1.0, 0.9), (2.32, 0.45, 0.5), (4.25, 0.2, 0.25)];
	for i in 0..buf.len().saturating_sub(start) {
		let t = i as f64 / RATE;
		let mut v = 0.0;
		for (mul, amp, dec) in PARTIALS {
			v += (2.0 * PI * f * mul * t).sin() * amp * (-t / dec).exp();
		}
		add(buf, start + i, v * vol * (t / 0.003).min(1.0));
	}
}

fn reverb(dry: &[f32], wet: f64) -> Vec<f32> {
	struct Comb {
		buf: Vec<f32>,
		i: usize,
		lp: f64,
	}
	struct AllPass {
		buf: Vec<f32>,
		i: usize,
	}
	let mut combs: Vec<Comb> = [0.0297, 0.0371, 0.0411, 0.0437]
		.iter()
		.map(|d| Comb { buf: vec![0.0; (d * RATE).floor() as usize], i: 0, lp: 0.0 })
		.collect();
	let mut aps: Vec<AllPass> =
		[0.005, 0.0017].iter().map(|d| AllPass { buf: vec![0.0; (d * RATE).floor() as usize], i: 0 }).collect();
	let mut out = vec![0f32; dry.len()];
	for n in 0..dry.len() {
		let mut s = 0.0;
		for c in combs.iter_mut() {
			let y = c.buf[c.i] as f64;
			c.lp = y * 0.6 + c.lp * 0.4; // damping
			c.buf[c.i] = (dry[n] as f64 + c.lp * 0.74) as f32;
			c.i = (c.i + 1) % c.buf.len();
			s += y;
		}
		s *= 0.25;
		for a in aps.iter_mut() {
			let y = a.buf[a.i] as f64;
			a.buf[a.i] = (s + y * 0.5) as f32;
			a.i = (a.i + 1) % a.buf.len();
			s = y - s * 0.5;
		}
		out[n] = (dry[n] as f64 + s * wet) as f32;
	}
	out
}

fn to_wav(samples: &[f32], peak: f64) -> Vec<u8> {
	let max = samples.iter().fold(0.0f64, |m, &v| m.max((v as f64).abs()));
	let gain = if max > 0.0 { peak / max } else { 1.0 };
	let fade_len = (RATE * 0.05).floor();
	let data_len = samples.len() as u32 * 2;
	let mut w = Vec::with_capacity(44 + data_len as usize);
	w.extend_from_slice(b"RIFF");
	w.extend_from_slice(&(36 + data_len).to_le_bytes());
	w.extend_from_slice(b"WAVEfmt ");
	w.extend_from_slice(&16u32.to_le_bytes());
	w.extend_from_slice(&1u16.to_le_bytes()); // PCM
	w.extend_from_slice(&1u16.to_le_bytes()); // mono
	w.extend_from_slice(&(RATE as u32).to_le_bytes());
	w.extend_from_slice(&(RATE as u32 * 2).to_le_bytes());
	w.extend_from_slice(&2u16.to_le_bytes());
	w.extend_from_slice(&16u16.to_le_bytes());
	w.extend_from_slice(b"data");
	w.extend_from_slice(&data_len.to_le_bytes());
	for (i, &v) in samples.iter().enumerate() {
		let fade = ((samples.len() - i) as f64 / fade_len).min(1.0);
		let s = js_round(v as f64 * gain * fade * 32767.0) as i16;
		w.extend_from_slice(&s.to_le_bytes());
	}
	w
}

pub fn alert_wav() -> Vec<u8> {
	let mut b = vec![0f32; (RATE * 1.6).floor() as usize];
	drop(&mut b, 0.0, 1050.0, 2.0, 0.04, 0.7);
	drop(&mut b, 0.2, 820.0, 2.3, 0.045, 0.6);
	ting(&mut b, 0.42, 1568.0, 0.3);
	to_wav(&reverb(&b, 0.3), 0.55)
}

pub fn drink_wav() -> Vec<u8> {
	let mut b = vec![0f32; (RATE * 0.9).floor() as usize];
	let bubbles = [(0.0, 700.0, 0.7), (0.06, 980.0, 0.55), (0.11, 820.0, 0.5), (0.17, 1200.0, 0.45), (0.24, 1050.0, 0.35)];
	for (at, f0, vol) in bubbles {
		drop(&mut b, at, f0, 1.9, 0.03, vol);
	}
	to_wav(&reverb(&b, 0.25), 0.45)
}

fn file(kind: Sound) -> PathBuf {
	std::env::temp_dir().join(match kind {
		Sound::Alert => "opendeck-bodyhydration-alert.wav",
		Sound::Drink => "opendeck-bodyhydration-drink.wav",
	})
}

pub fn write_sounds() -> std::io::Result<()> {
	std::fs::write(file(Sound::Alert), alert_wav())?;
	std::fs::write(file(Sound::Drink), drink_wav())
}

/// Plays a sound through PipeWire, PulseAudio or ALSA, whichever is installed.
/// Never blocks: the player runs in the background and is reaped on its own thread.
pub fn play(kind: Sound) {
	let path = file(kind);
	if !path.exists()
		&& let Err(e) = write_sounds()
	{
		log::error!("sound file: {e}");
		return;
	}
	for bin in ["/usr/bin/pw-play", "/usr/bin/paplay", "/usr/bin/aplay"] {
		if !std::path::Path::new(bin).exists() {
			continue;
		}
		let mut cmd = Command::new(bin);
		if bin.ends_with("aplay") {
			cmd.arg("-q");
		}
		// OpenDeck may run from an AppImage whose library overrides break host binaries.
		for var in ["LD_LIBRARY_PATH", "LD_PRELOAD", "GIO_EXTRA_MODULES", "GSETTINGS_SCHEMA_DIR", "GDK_PIXBUF_MODULE_FILE"] {
			cmd.env_remove(var);
		}
		match cmd.arg(&path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
			Ok(mut child) => {
				std::thread::spawn(move || child.wait());
				return;
			}
			Err(e) => log::warn!("{bin}: {e}"),
		}
	}
}
