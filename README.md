# opendeck-body-hydration

**Body Hydration** is a plugin for [OpenDeck](https://github.com/nekename/OpenDeck) that puts an animated glass of your drink on a Stream Deck key: water, juice in any colour, cola, beer, tea, coffee, milk or lemonade. Over your reminder interval the water slowly drains away. When the glass is empty, the key starts pulsing **DRINK!**. Press it after you drink and the glass refills. It is a small native Linux binary built on the [OpenAction API Rust crate](https://github.com/OpenActionAPI/rust), so there is nothing else to install.

![animation preview](docs/preview.gif)

![states: full, half, almost empty, DRINK!, refilling, refilled](docs/states.png)

⬇️ **Download ready-to-install zip:** [`BodyHydration.zip`](https://github.com/MSpiechowicz/opendeck-body-hydration/releases/latest/download/BodyHydration.zip) (always the latest version; release notes and older versions are on the [Releases page](https://github.com/MSpiechowicz/opendeck-body-hydration/releases/latest)). See [Installation](#installation) below.

## What it does

| State | Key shows |
|---|---|
| Draining | The water level drops in proportion to the time left, with gently moving waves. The bottom of the key shows the time left (`42m`, `1h05m`, `30s`) and today's count (`3/8`). The border is blue, and turns amber when less than 25 % is left. |
| Empty | The glass wobbles while a drop falls into it, and **DRINK!** pulses in red. Two water drops and a soft glass *ting* play once (optional). |
| Press the key | Water pours in, splashes and fills the glass. A `+1` floats up, the border flashes green, a quick bubbling sound plays and the timer restarts. |
| Hold the key | A ring fills on the key. Let go after about 1 s (white ring, **Undo drink**) to undo the last drink, for when you pressed the key by mistake. Keep holding until the second, amber ring fills (**Reset today**, 3 s) to reset today's count to 0. A quick press never shows the ring. |

The daily count resets at local midnight and turns green when you reach your goal. Timer and count are saved in the key's settings, so they survive an OpenDeck restart.

### Settings (property inspector)

- **Drink**: water, juice, cola, beer, tea, coffee, milk or lemonade, picked from tiles that show each drink as it looks on the key. Each has its own look: rising bubbles in cola, beer and lemonade, a foam head on beer, pulp in juice, crema on coffee, and a lemon wedge with ice in lemonade. The key's border takes the drink's colour (it still turns amber when the glass is nearly empty and red for **DRINK!**).
- **Juice colour** (for juice): orange, apple, cherry, grape, pineapple, carrot, tomato, multivitamin, or any custom colour
- **Remind every**: 5–180 min (default 60)
- **Daily goal**: 1–20 glasses (default 8)
- **Sound**: on/off. The plugin synthesises the sounds itself (water drops with a little room reverb, no audio files) and plays them through `pw-play`, `paplay` or `aplay`.
- **Test alert**, **Test drink** and **Reset today** buttons

## Requirements

- Linux (x86_64 or aarch64, glibc ≥ 2.35) + OpenDeck ≥ 6.0
- optional, for sound: PipeWire (`pw-play`), PulseAudio (`paplay`) or ALSA (`aplay`)

## Installation

### Option A: from OpenDeck's plugin store (once listed)

The plugin is submitted to the [OpenAction plugin catalogue](https://github.com/OpenActionAPI/plugins). Once it is accepted, open **Plugins** in OpenDeck, search for **Body Hydration** and click install.

### Option B: from the zip

1. **Download the zip:** [`BodyHydration.zip`](https://github.com/MSpiechowicz/opendeck-body-hydration/releases/latest/download/BodyHydration.zip).
   It always points to the latest release. The [Releases page](https://github.com/MSpiechowicz/opendeck-body-hydration/releases/latest) has the version number, release notes and older versions.
2. **Install it in OpenDeck:** open OpenDeck and go to **Plugins → Install from file**, then pick the downloaded zip.
   Don't unpack it first. The zip has the `io.github.mspiechowicz.bodyhydration.sdPlugin/` folder at its root, which is the layout OpenDeck expects.
3. **Put it on a key:** find the **Body Hydration** category in the action list and drag **Body Hydration** onto a key. You don't need to restart anything.
4. **Set it up (optional):** select the key to open its settings. Choose the interval and your daily goal, and use **Test alert** to check the sound.

To update, download the newer zip and install it the same way.

### Option C: from source (git clone)

Needs a Rust toolchain ([rustup](https://rustup.rs)).

```bash
# 1. Clone the repo, build the binary into the plugin folder and link it into OpenDeck
git clone https://github.com/MSpiechowicz/opendeck-body-hydration.git
cd opendeck-body-hydration
./build-zip.sh   # builds target/release/bodyhydration and copies it into the plugin folder
ln -s "$PWD/io.github.mspiechowicz.bodyhydration.sdPlugin" ~/.config/opendeck/plugins/

# (or copy the folder instead of linking it:
#  cp -r io.github.mspiechowicz.bodyhydration.sdPlugin ~/.config/opendeck/plugins/ )

# 2. Restart OpenDeck
pkill -x opendeck || true
setsid opendeck >/dev/null 2>&1 &
```

Then add **Body Hydration** to a key, as in step 3 above. With a symlink, `git pull`, `./build-zip.sh` and an OpenDeck restart are all you need to update.

> The folder is named after the plugin UUID (`io.github.mspiechowicz.bodyhydration`), because OpenDeck requires the directory name to match the UUID in `manifest.json`.

### Upgrading from Water Reminder

The plugin used to be called **Water Reminder**, with the ID `io.github.mspiechowicz.waterreminder`. Since the rename to **Body Hydration** it has a new ID, `io.github.mspiechowicz.bodyhydration`, so OpenDeck treats it as a separate plugin: put the key on your deck again after installing (its interval and goal start from the defaults), then remove **Water Reminder** on OpenDeck's **Plugins** page.

The older third-party `com.carlesbalsach.waterreminder` plugin can stay installed alongside, or be removed the same way.

### Troubleshooting

- **The key stays on the static glass image:** the plugin binary did not start. Look at `~/.local/share/opendeck/logs/plugins/io.github.mspiechowicz.bodyhydration.sdPlugin.log`. A source checkout needs `./build-zip.sh` first, which puts the binary into the plugin folder.
- **No sound:** check that **Sound** is on in the key's settings and press **Test alert**. The plugin needs `pw-play` (PipeWire), `paplay` (PulseAudio) or `aplay` (ALSA) in `/usr/bin`.

## Releases (automatic)

Every push to `main` that changes the plugin folder, the Rust sources (`src/`, `Cargo.*`) or `build-zip.sh` triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which:

1. runs the tests and builds the binary for x86_64 and aarch64 Linux,
2. works out the next version with `tools/next-version.py` from the [Conventional Commits](https://www.conventionalcommits.org/) messages since the last tag: `fix:` and anything else bump the patch number, `feat:` bumps minor, and `type!:` or `BREAKING CHANGE` bumps major. If you raise `Version` in `manifest.json` yourself, that version is used as it is.
3. writes the version into `manifest.json` and commits it back to `main` (`chore(release): vX.Y.Z`),
4. builds `dist/BodyHydration.zip` and publishes it as GitHub Release `vX.Y.Z`.

OpenDeck's plugin store installs the zip from the latest release, and the download link at the top of this README always points to it.

Local commands:

```bash
cargo test --release       # unit tests + a protocol test that plays OpenDeck against the binary
./build-zip.sh             # builds the binary, then dist/BodyHydration.zip (version from manifest.json)
tools/make-icons.sh        # renders every icon SVG to PNG (1x + @2x) and docs/store-icon.png
python3 tools/next-version.py   # prints the version the next release would get
```

Animation preview: `node tools/preview.js /tmp/preview` renders every animation state to PNG frames + `preview.gif` with the release binary (needs rsvg-convert + ImageMagick).

## How it works

The plugin is a Rust binary built on the [`openaction`](https://crates.io/crates/openaction) crate, which handles the OpenAction WebSocket protocol. `src/main.rs` implements the action's events and a ~15 fps timer. `src/reminder.rs` holds each key's timer and count and handles the press and hold gestures. `src/render.rs` is a pure frame renderer: given a state and a time, it returns a 144×144 SVG. The plugin pushes frames with `setImage` at about 15 fps during the refill and alert animations and about 7 fps while the glass drains, and it skips frames that have not changed. `src/sound.rs` synthesises the sounds into two small WAV files in the temp folder and plays them with the system player.

## Repo layout

```
├── .github/workflows/release.yml # test, build, auto version + zip + GitHub Release on push to main
├── Cargo.toml / Cargo.lock      # Rust package
├── src/
│   ├── main.rs                  # OpenAction action, frame timer, dev commands
│   ├── reminder.rs              # timer/count state, press + hold gestures
│   ├── render.rs                # animated SVG frames (waves, pour, alert)
│   └── sound.rs                 # synthesised alert/drink sounds
├── tests/protocol.rs            # fake OpenDeck server driving the real binary
├── build-zip.sh                 # builds the binary and packages dist/BodyHydration.zip
├── docs/                        # preview GIF, state strip, store icon
├── tools/
│   ├── next-version.py          # next release version from Conventional Commits
│   ├── make-icons.sh            # SVG -> PNG icons
│   └── preview.js               # offline frame/GIF renderer
└── io.github.mspiechowicz.bodyhydration.sdPlugin/
    ├── manifest.json            # plugin + action definition
    ├── <target>/bin/bodyhydration # the binary (built, not in git)
    ├── pi/inspector.html        # settings panel
    ├── icon.svg / icon.png      # plugin icon (+ @2x)
    └── icons/                   # action list icon + default key image (SVG + PNG)
```

## License

See [LICENSE](LICENSE).
