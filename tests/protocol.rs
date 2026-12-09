//! Plays OpenDeck: a local WebSocket server starts the real plugin binary with the
//! usual CLI flags and checks what it sends back for each event of the OpenAction API.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::{WebSocketStream, accept_async, tungstenite::Message};

const ACTION: &str = "io.github.mspiechowicz.bodyhydration.glass";
const CTX: &str = "dev.Keypad.0.0";

type Ws = WebSocketStream<tokio::net::TcpStream>;

async fn recv(ws: &mut Ws) -> Value {
	loop {
		let msg = tokio::time::timeout(Duration::from_secs(3), ws.next()).await.expect("plugin went quiet").unwrap().unwrap();
		if let Message::Text(t) = msg {
			return serde_json::from_str(&t).unwrap();
		}
	}
}

/// Waits for the next message with this event name, skipping animation frames etc.
async fn expect(ws: &mut Ws, event: &str) -> Value {
	loop {
		let m = recv(ws).await;
		if m["event"] == event {
			return m;
		}
	}
}

async fn send(ws: &mut Ws, v: Value) {
	ws.send(Message::Text(v.to_string().into())).await.unwrap();
}

fn instance_event(event: &str, settings: Value) -> Value {
	json!({ "event": event, "action": ACTION, "context": CTX, "device": "dev",
		"payload": { "settings": settings, "coordinates": { "row": 0, "column": 0 },
			"controller": "Keypad", "state": 0, "isInMultiAction": false } })
}

#[tokio::test]
async fn talks_openaction() {
	let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
	let port = listener.local_addr().unwrap().port().to_string();
	let info = json!({ "application": { "platform": "linux", "version": "test" },
		"plugin": { "uuid": "io.github.mspiechowicz.bodyhydration", "version": "0" }, "devices": [] });
	let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_bodyhydration"))
		.args(["-port", &port, "-pluginUUID", "io.github.mspiechowicz.bodyhydration", "-registerEvent", "registerPlugin"])
		.arg("-info")
		.arg(info.to_string())
		.kill_on_drop(true)
		.spawn()
		.unwrap();
	let (stream, _) = tokio::time::timeout(Duration::from_secs(5), listener.accept()).await.unwrap().unwrap();
	let mut ws = accept_async(stream).await.unwrap();

	let reg = recv(&mut ws).await;
	assert_eq!(reg, json!({ "event": "registerPlugin", "uuid": "io.github.mspiechowicz.bodyhydration" }));

	// A key that drank 10 minutes ago, 2 glasses today: settings survive the restart.
	let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
	let today = today_from_plugin(&mut ws).await;
	send(&mut ws, instance_event("willAppear", json!({ "interval": 30, "goal": 6, "count": 2, "countDay": today, "lastDrank": now - 600_000, "sound": false }))).await;
	let title = expect(&mut ws, "setTitle").await;
	assert_eq!(title["context"], CTX);
	assert_eq!(title["payload"]["title"], "");
	let saved = expect(&mut ws, "setSettings").await;
	assert_eq!(saved["payload"]["count"], 2);
	assert_eq!(saved["payload"]["interval"], 30);
	let pi = expect(&mut ws, "sendToPropertyInspector").await;
	assert_eq!(pi["payload"]["type"], "state");
	let img = expect(&mut ws, "setImage").await;
	let svg = decode_svg(&img);
	assert!(svg.contains(">20m</tspan>") && svg.contains(">2/6</tspan>"), "{svg}");

	// Short press: +1 drink, saved, refill animation drawn.
	send(&mut ws, instance_event("keyDown", Value::Null)).await;
	send(&mut ws, instance_event("keyUp", Value::Null)).await;
	let saved = expect(&mut ws, "setSettings").await;
	assert_eq!(saved["payload"]["count"], 3);
	assert!(decode_svg(&expect(&mut ws, "setImage").await).contains("Nice!"));

	// Hold ~1 s and let go: undo the drink.
	send(&mut ws, instance_event("keyDown", Value::Null)).await;
	tokio::time::sleep(Duration::from_millis(900)).await;
	send(&mut ws, instance_event("keyUp", Value::Null)).await;
	let saved = expect(&mut ws, "setSettings").await;
	assert_eq!(saved["payload"]["count"], 2);

	// Property inspector: opening it gets the state, config changes the interval.
	send(&mut ws, json!({ "event": "propertyInspectorDidAppear", "action": ACTION, "context": CTX, "device": "dev" })).await;
	assert_eq!(expect(&mut ws, "sendToPropertyInspector").await["payload"]["settings"]["count"], 2);
	let tiles = loop {
		let m = expect(&mut ws, "sendToPropertyInspector").await;
		if m["payload"]["type"] == "drinks" {
			break m["payload"].clone();
		}
	};
	let ids: Vec<&str> = tiles["drinks"].as_array().unwrap().iter().map(|d| d["id"].as_str().unwrap()).collect();
	assert_eq!(ids, ["water", "juice", "cola", "beer", "tea", "coffee", "milk", "lemonade"]);
	assert!(tiles["drinks"][1]["svg"].as_str().unwrap().starts_with("<svg"));

	// Picking a juice colour saves it, redraws the tiles, and paints the key.
	send(&mut ws, json!({ "event": "sendToPlugin", "action": ACTION, "context": CTX,
		"payload": { "type": "config", "interval": 30, "goal": 6, "sound": false, "drink": "juice", "juice": "#9b59d0" } })).await;
	// In any order: the saved settings, new tiles, and the key in the juice colour.
	let (mut saved, mut tiles, mut painted) = (false, false, false);
	while !(saved && tiles && painted) {
		let m = recv(&mut ws).await;
		match m["event"].as_str() {
			Some("setSettings") => {
				assert_eq!((m["payload"]["drink"].clone(), m["payload"]["juice"].clone()), (json!("juice"), json!("#9b59d0")));
				saved = true;
			}
			Some("sendToPropertyInspector") if m["payload"]["type"] == "drinks" => tiles = true,
			Some("setImage") if decode_svg(&m).contains(r##"stroke="#9b59d0""##) => painted = true,
			_ => {}
		}
	}

	send(&mut ws, json!({ "event": "sendToPlugin", "action": ACTION, "context": CTX,
		"payload": { "type": "config", "interval": 90, "goal": 10, "sound": false } })).await;
	let saved = expect(&mut ws, "setSettings").await;
	assert_eq!((saved["payload"]["interval"].clone(), saved["payload"]["goal"].clone()), (json!(90), json!(10)));
	send(&mut ws, json!({ "event": "sendToPlugin", "action": ACTION, "context": CTX, "payload": { "type": "resetCount" } })).await;
	assert_eq!(expect(&mut ws, "setSettings").await["payload"]["count"], 0);

	// Closing the connection ends the plugin.
	ws.close(None).await.unwrap();
	while let Ok(Some(_)) = tokio::time::timeout(Duration::from_secs(3), ws.next()).await {}
	drop(ws);
	let status = tokio::time::timeout(Duration::from_secs(3), child.wait()).await.expect("plugin did not exit").unwrap();
	assert!(status.success());
}

fn decode_svg(img: &Value) -> String {
	let url = img["payload"]["image"].as_str().unwrap();
	let b64 = url.strip_prefix("data:image/svg+xml;base64,").expect("svg data url");
	let mut out = Vec::new();
	let val = |c: u8| match c {
		b'A'..=b'Z' => c - b'A',
		b'a'..=b'z' => c - b'a' + 26,
		b'0'..=b'9' => c - b'0' + 52,
		b'+' => 62,
		_ => 63,
	};
	for chunk in b64.as_bytes().chunks(4) {
		let n = chunk.iter().filter(|&&c| c != b'=').fold(0u32, |n, &c| n << 6 | val(c) as u32) << (6 * chunk.iter().filter(|&&c| c == b'=').count());
		let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
		out.extend_from_slice(&bytes[..3 - chunk.iter().filter(|&&c| c == b'=').count()]);
	}
	String::from_utf8(out).unwrap()
}

/// Today's local date as the plugin computes it, read back from a throwaway key.
async fn today_from_plugin(ws: &mut Ws) -> String {
	send(ws, json!({ "event": "willAppear", "action": ACTION, "context": "probe", "device": "dev",
		"payload": { "settings": {}, "controller": "Keypad", "state": 0, "isInMultiAction": false } })).await;
	let day = expect(ws, "setSettings").await["payload"]["countDay"].as_str().unwrap().to_string();
	send(ws, json!({ "event": "willDisappear", "action": ACTION, "context": "probe", "device": "dev",
		"payload": { "settings": {}, "controller": "Keypad", "state": 0, "isInMultiAction": false } })).await;
	day
}
