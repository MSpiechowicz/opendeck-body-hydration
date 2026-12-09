# opendeck-water-reminder

**WaterReminder** is a plugin for [OpenDeck](https://github.com/nekename/OpenDeck) that puts an animated glass of water on a Stream Deck key. Over your reminder interval the water slowly drains away. When the glass is empty, the key starts pulsing **DRINK!**. Press it after you drink and the glass refills. It runs on Linux with no dependencies beyond plain Node.js ≥ 22.

![animation preview](docs/preview.gif)

![states: full, half, almost empty, DRINK!, refilling, refilled](docs/states.png)

⬇️ **Download ready-to-install zip:** [`WaterReminder.zip`](https://github.com/MSpiechowicz/opendeck-water-reminder/releases/latest/download/WaterReminder.zip) (always the latest version; release notes and older versions are on the [Releases page](https://github.com/MSpiechowicz/opendeck-water-reminder/releases/latest)). See [Installation](#installation) below.

## What it does

| State | Key shows |
|---|---|
| Draining | The water level drops in proportion to the time left, with gently moving waves. The bottom of the key shows the time left (`42m`, `1h05m`, `30s`) and today's count (`3/8`). The border is blue, and turns amber when less than 25 % is left. |
| Empty | The glass wobbles while a drop falls into it, and **DRINK!** pulses in red. Two water drops and a soft glass *ting* play once (optional). |
| Press the key | Water pours in, splashes and fills the glass. A `+1` floats up, the border flashes green, a quick bubbling sound plays and the timer restarts. |
| Hold the key | A ring fills on the key. Let go after about 1 s (white ring, **Undo drink**) to undo the last drink, for when you pressed the key by mistake. Keep holding until the second, amber ring fills (**Reset today**, 3 s) to reset today's count to 0. A quick press never shows the ring. |

The daily count resets at local midnight and turns green when you reach your goal. Timer and count are saved in the key's settings, so they survive an OpenDeck restart.

### Settings (property inspector)

- **Remind every**: 5–180 min (default 60)
- **Daily goal**: 1–20 glasses (default 8)
- **Sound**: on/off. The plugin synthesises the sounds itself (water drops with a little room reverb, no audio files) and plays them through `pw-play`, `paplay` or `aplay`.
- **Test alert**, **Test drink** and **Reset today** buttons

## Requirements

- Linux + OpenDeck ≥ 6.0
- Node.js ≥ 22 on the system (built-in WebSocket client; override the path with the `WATER_NODE` env var)
- optional, for sound: PipeWire (`pw-play`), PulseAudio (`paplay`) or ALSA (`aplay`)

## Installation

### Option A: from OpenDeck's plugin store (once listed)

The plugin is submitted to the [OpenAction plugin catalogue](https://github.com/OpenActionAPI/plugins). Once it is accepted, open **Plugins** in OpenDeck, search for **WaterReminder** and click install.

### Option B: from the zip

1. **Download the zip:** [`WaterReminder.zip`](https://github.com/MSpiechowicz/opendeck-water-reminder/releases/latest/download/WaterReminder.zip).
   It always points to the latest release. The [Releases page](https://github.com/MSpiechowicz/opendeck-water-reminder/releases/latest) has the version number, release notes and older versions.
2. **Install it in OpenDeck:** open OpenDeck and go to **Plugins → Install from file**, then pick the downloaded zip.
   Don't unpack it first. The zip has the `io.github.mspiechowicz.waterreminder.sdPlugin/` folder at its root, which is the layout OpenDeck expects.
3. **Put it on a key:** find the **Water Reminder** category in the action list and drag **Water Reminder** onto a key. You don't need to restart anything.
4. **Set it up (optional):** select the key to open its settings. Choose the interval and your daily goal, and use **Test alert** to check the sound.

To update, download the newer zip and install it the same way.

### Option C: from source (git clone)

```bash
# 1. Clone the repo and link the plugin into OpenDeck's plugins directory
git clone https://github.com/MSpiechowicz/opendeck-water-reminder.git
cd opendeck-water-reminder
ln -s "$PWD/io.github.mspiechowicz.waterreminder.sdPlugin" ~/.config/opendeck/plugins/

# (or copy the folder instead of linking it:
#  cp -r io.github.mspiechowicz.waterreminder.sdPlugin ~/.config/opendeck/plugins/ )

# 2. Restart OpenDeck
pkill -x opendeck || true
setsid opendeck >/dev/null 2>&1 &
```

Then add **Water Reminder** to a key, as in step 3 above. With a symlink, `git pull` and an OpenDeck restart are all you need to update.

> The folder is named after the plugin UUID (`io.github.mspiechowicz.waterreminder`), because OpenDeck requires the directory name to match the UUID in `manifest.json`.

### Replacing the old Water Reminder plugin

If you installed an early build with the ID `local.frogius.waterreminder`, remove it: this release uses the new ID `io.github.mspiechowicz.waterreminder`, so put the key on your deck again after installing.

If you have the old `com.carlesbalsach.waterreminder` plugin installed, remove it on OpenDeck's **Plugins** page, or delete `~/.config/opendeck/plugins/com.carlesbalsach.waterreminder.sdPlugin` and restart OpenDeck. The two plugins can run side by side, so removing the old one is optional.

### Troubleshooting

- **The key stays on the static glass image:** the plugin couldn't find Node.js ≥ 22. Check `node --version`. If Node is somewhere unusual, start OpenDeck with `WATER_NODE=/path/to/node`.
- **No sound:** check that **Sound** is on in the key's settings and press **Test alert**. The plugin needs `pw-play` (PipeWire), `paplay` (PulseAudio) or `aplay` (ALSA) in `/usr/bin`.

## Releases (automatic)

Every push to `main` that changes the plugin folder (or `build-zip.sh`) triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which:

1. works out the next version with `tools/next-version.py` from the [Conventional Commits](https://www.conventionalcommits.org/) messages since the last tag: `fix:` and anything else bump the patch number, `feat:` bumps minor, and `type!:` or `BREAKING CHANGE` bumps major. If you raise `Version` in `manifest.json` yourself, that version is used as it is.
2. writes the version into `manifest.json` and commits it back to `main` (`chore(release): vX.Y.Z`),
3. builds `dist/WaterReminder.zip` and publishes it as GitHub Release `vX.Y.Z`.

OpenDeck's plugin store installs the zip from the latest release, and the download link at the top of this README always points to it.

Local commands:

```bash
./build-zip.sh             # dist/WaterReminder.zip (the version comes from manifest.json)
tools/make-icons.sh        # renders every icon SVG to PNG (1x + @2x) and docs/store-icon.png
python3 tools/next-version.py   # prints the version the next release would get
```

Animation preview: `node tools/preview.js /tmp/preview` renders every animation state to PNG frames + `preview.gif` (needs rsvg-convert + ImageMagick).

## How it works

`run.sh` starts `plugin.js` with the host Node and clears any AppImage/Flatpak environment first. `plugin.js` talks to OpenDeck over the Stream Deck SDK v2 WebSocket protocol. `render.js` is a pure frame renderer: given a state and a time, it returns a 144×144 SVG. The plugin pushes frames with `setImage` at about 15 fps during the refill and alert animations and about 7 fps while the glass drains, and it skips frames that have not changed.

## Repo layout

```
├── .github/workflows/release.yml # auto version + zip + GitHub Release on push to main
├── build-zip.sh                 # packages the plugin into dist/WaterReminder.zip
├── docs/                        # preview GIF, state strip, store icon
├── tools/
│   ├── next-version.py          # next release version from Conventional Commits
│   ├── make-icons.sh            # SVG -> PNG icons
│   └── preview.js               # offline frame/GIF renderer
└── io.github.mspiechowicz.waterreminder.sdPlugin/
    ├── manifest.json            # plugin + action definition
    ├── run.sh                   # launcher: finds Node ≥ 22, scrubs AppImage/Flatpak env
    ├── plugin.js                # SDK v2 protocol, timer/count state, sound
    ├── render.js                # animated SVG frames (waves, pour, alert)
    ├── sound.js                 # synthesised alert/drink sounds
    ├── pi/inspector.html        # settings panel
    ├── icon.svg / icon.png      # plugin icon (+ @2x)
    └── icons/                   # action list icon + default key image (SVG + PNG)
```

## License

See [LICENSE](LICENSE).
