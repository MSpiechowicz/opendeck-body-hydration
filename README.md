# opendeck-water-reminder

**WaterReminder** is a plugin for [OpenDeck](https://github.com/nekename/OpenDeck) that puts an animated glass of water on a Stream Deck key. Over your reminder interval the water slowly drains away. When the glass is empty, the key starts pulsing **DRINK!**. Press it after you drink and the glass refills. It runs on Linux with no dependencies beyond plain Node.js ≥ 22.

![animation preview](docs/preview.gif)

![states: full, half, almost empty, DRINK!, refilling, refilled](docs/states.png)

⬇️ **Download ready-to-install zip:** [`WaterReminder-v1.0.0.zip`](https://github.com/MSpiechowicz/opendeck-water-reminder/raw/main/dist/WaterReminder-v1.0.0.zip) (direct download; the file itself is at [`dist/WaterReminder-v1.0.0.zip`](https://github.com/MSpiechowicz/opendeck-water-reminder/blob/main/dist/WaterReminder-v1.0.0.zip)). See [Installation](#installation) below.

## What it does

| State | Key shows |
|---|---|
| Draining | The water level drops in proportion to the time left, with gently moving waves. The bottom of the key shows the time left (`42m`, `1h05`, `30s`) and today's count (`3/8`). The border is blue, and turns amber when less than 25 % is left. |
| Empty | The glass wobbles while a drop falls into it, and **DRINK!** pulses in red. Two water drops and a soft glass *ting* play once (optional). |
| Press the key | Water pours in, splashes and fills the glass. A `+1` floats up, the border flashes green, a quick bubbling sound plays and the timer restarts. |
| Hold the key (~1 s) | Undoes the last drink, for when you pressed the key by mistake. |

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

### Option A: from the zip (easiest)

1. **Download the zip:** [`WaterReminder-v1.0.0.zip`](https://github.com/MSpiechowicz/opendeck-water-reminder/raw/main/dist/WaterReminder-v1.0.0.zip).
   You can also open [`dist/WaterReminder-v1.0.0.zip`](https://github.com/MSpiechowicz/opendeck-water-reminder/blob/main/dist/WaterReminder-v1.0.0.zip) on GitHub and click **Download raw file**.
2. **Install it in OpenDeck:** open OpenDeck and go to **Plugins → Install from file**, then pick the downloaded zip.
   Don't unpack it first. The zip has the `local.frogius.waterreminder.sdPlugin/` folder at its root, which is the layout OpenDeck expects.
3. **Put it on a key:** find the **Water Reminder** category in the action list and drag **Water Reminder** onto a key. You don't need to restart anything.
4. **Set it up (optional):** select the key to open its settings. Choose the interval and your daily goal, and use **Test alert** to check the sound.

To update, download the newer zip and install it the same way.

### Option B: from source (git clone)

```bash
# 1. Clone the repo and link the plugin into OpenDeck's plugins directory
git clone https://github.com/MSpiechowicz/opendeck-water-reminder.git
cd opendeck-water-reminder
ln -s "$PWD/local.frogius.waterreminder.sdPlugin" ~/.config/opendeck/plugins/

# (or copy the folder instead of linking it:
#  cp -r local.frogius.waterreminder.sdPlugin ~/.config/opendeck/plugins/ )

# 2. Restart OpenDeck
pkill -x opendeck || true
setsid opendeck >/dev/null 2>&1 &
```

Then add **Water Reminder** to a key, as in step 3 above. With a symlink, `git pull` and an OpenDeck restart are all you need to update.

> The folder is named after the plugin UUID (`local.frogius.waterreminder`), because OpenDeck requires the directory name to match the UUID in `manifest.json`.

### Replacing the old Water Reminder plugin

If you have the old `com.carlesbalsach.waterreminder` plugin installed, remove it on OpenDeck's **Plugins** page, or delete `~/.config/opendeck/plugins/com.carlesbalsach.waterreminder.sdPlugin` and restart OpenDeck. The two plugins can run side by side, so removing the old one is optional.

### Troubleshooting

- **The key stays on the static glass image:** the plugin couldn't find Node.js ≥ 22. Check `node --version`. If Node is somewhere unusual, start OpenDeck with `WATER_NODE=/path/to/node`.
- **No sound:** check that **Sound** is on in the key's settings and press **Test alert**. The plugin needs `pw-play` (PipeWire), `paplay` (PulseAudio) or `aplay` (ALSA) in `/usr/bin`.

## Development

```bash
./build-zip.sh                      # dist/WaterReminder-v<version>.zip
node tools/preview.js /tmp/preview  # renders every animation state to PNG frames + preview.gif (needs rsvg-convert + ImageMagick)
```

## How it works

`run.sh` starts `plugin.js` with the host Node and clears any AppImage/Flatpak environment first. `plugin.js` talks to OpenDeck over the Stream Deck SDK v2 WebSocket protocol. `render.js` is a pure frame renderer: given a state and a time, it returns a 144×144 SVG. The plugin pushes frames with `setImage` at about 15 fps during the refill and alert animations and about 7 fps while the glass drains, and it skips frames that have not changed.

## Repo layout

```
├── build-zip.sh                 # packages the plugin into dist/WaterReminder-v<version>.zip
├── dist/                        # ready-to-install zip
├── docs/                        # preview GIF + state strip for this README
├── tools/preview.js             # offline frame/GIF renderer
└── local.frogius.waterreminder.sdPlugin/
    ├── manifest.json            # plugin + action definition
    ├── run.sh                   # launcher: finds Node ≥ 22, scrubs AppImage/Flatpak env
    ├── plugin.js                # SDK v2 protocol, timer/count state, sound
    ├── render.js                # animated SVG frames (waves, pour, alert)
    ├── sound.js                 # synthesised alert/drink sounds
    ├── pi/inspector.html        # settings panel
    ├── icon.svg                 # plugin icon
    └── icons/                   # action list icon + default key image
```

## License

See [LICENSE](LICENSE).
