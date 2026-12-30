# open-cgs2, stripped down

Firmware for the **Qingping Air Monitor 2 (CGS2)** in Rust and QML, cut down from
[open-cgs2](https://github.com/kiri11/open-cgs2) to a base to build on: the screen is a small component kit and four demo
pages made with it.

What is left:

- **`sensord`** reads the sensors, keeps the history on the device, feeds the watchdog and
  publishes the readings to Home Assistant over MQTT.
- **`panel`** keeps the backlight: it follows the room's light, the power key switches the screen,
  and holding the key powers the device off.
- **The screen** is QML drawn by the firmware's own Qt: the kit in `ui/qml/kit` and demo pages in
  `ui/qml/screens`, swiped through left and right. On a device the readings are sensord's.
- **No cloud,** ADB that accepts only your PC's key, SSH with keys only, and a fallback to the stock
  firmware after three failed boots.

## The kit

`ui/qml/kit` is a QML module: `import "kit"` from `ui/qml`, or `import "../kit"` from a folder
next to it. `Theme` holds the colours, type, spacing and air-quality levels the rest take.

| Item | |
|---|---|
| `Label` | Text in a role of the type scale (`display`, `number`, `headline`, `title`, `body`, `label`, `caption`) and a tone (`primary`, `muted`, `accent`). |
| `Surface` | A rounded card, pressable if asked. |
| `Button` | `filled`, `tonal`, `ghost` or `danger`. |
| `Toggle`, `Slider`, `Segmented` | An on/off switch, a value in a range, one choice of a few. |
| `Chip` | A pill with a dot, for a state or a level. |
| `Reading` | A reading on a card with its unit and a bar in its level's colour. |
| `Ring`, `Sparkline` | A gauge and a trend line, drawn as GPU geometry (QtQuick.Shapes) off the GUI thread. |
| `ListRow` | A settings row: title, subtitle and whatever goes on the right. |
| `StatusBar`, `PageDots` | The time, Wi-Fi and battery; the page being shown. |
| `Dialog` | A question over a dimmed screen. |
| `PerfOverlay` | The frame rate while something moves, the longest frame and slow frames, with the last 30 seconds as bars; it also logs them to `screen.log`. In the demo it starts shown when `/userdata/open-cgs2/perf` has anything in it, and a tap on the time switches it. |

The kit avoids what the PX30's Mali-G31 draws slowly: no shaders, `layer.enabled`, blurs or
shadows, and nothing animates while nothing changes.

## The control panel

Every setting of the device in a browser, from anywhere, with the readings live, their history,
alarms, Wi-Fi, the plug, updates and logs: `server/` (Rust) on a server of your own and
`dashboard/` (Next.js). The device calls out to it, so no port opens at home, and what is changed on
either end reaches the other. [The control panel](docs/panel.md) has the set-up and the protocol.

## The stock screen

With a copy of the stock app (`QingSnow2App`, pulled from your own device) the device shows the
stock firmware's screen instead of the demo, in English, on sensord's readings and history.
Its files are Qingping's, so they are not in this repository: `scripts/bundle.sh` takes them from
`../stock/QingSnow2App` (or `STOCK_APP`) with `stockui`, which also leaves out the translations and
the language setting. A device that updates itself runs `stockui` on its own copy of the app.

An island at the top of the main pages shows what is going on: an update, a snoozed alarm, what
Spotify plays, CO2 past 1000 ppm. It grows into a card for a few seconds when something new
happens and on a tap.

**Voice commands**, in Russian: tap the page dots at the top, or hold the island, and speak after
"Слушаю…". It switches the plug, sets, cancels and turns off alarms, controls Spotify and the
brightness, opens pages and answers about the readings, the weather and the time
([the commands](docs/configuration.md#voice)). `voice` recognizes them on the device in a second or
so with [TinyASR](https://github.com/dkaraush/tinyasr) and reads the microphone only from the tap to
the end of the phrase. It needs its model, 40 MB, which releases go without:
`scripts/voice-model.sh` before `scripts/bundle.sh`.

It answers aloud what cannot be seen to have happened: questions, alarms and what went wrong, with
[RHVoice](https://github.com/RHVoice/RHVoice)'s voice Elena, more quietly in the quiet hours.
`scripts/voice-speech.sh` builds it (13 MB, Docker); without it the answers are only shown.

The summary page leads: the clock, the weather and CO2, temperature and humidity. The weather is
Saint Petersburg's unless `/userdata/open-cgs2/location.json` says otherwise
(`{"city": "…", "latitude": …, "longitude": …}`), merged from four Open-Meteo models (ECMWF, ICON,
GFS, MET Norway) and wttr.in: the median temperature, the sky most sources agree on, 24 hours and
7 days ahead, with Open-Meteo's air quality and UV. Alarms ring on the stock alarm pages, swelling
over 30 s and waking the screen (kept in `/userdata/open-cgs2/alarms.json`), and can be set from a phone on the
same Wi-Fi, or from anywhere through a relay on your own server: Settings → Phone shows a QR code of
their page; past 1000 ppm of CO2 a
chime and a card ask you to open a window, again every 45 minutes until it drops below 850, and
never before 8 am.

Pages of our own join the stock ones after the clock, in the stock cards' look; tap a small card to
bring it up:

- **Crypto**: BTC, ETH and SOL from Binance, with the last 24 hours. With
  `/userdata/open-cgs2/portfolio.json` (`{"BTC": 0.05, "ETH": {"amount": 1.2, "cost": 2400}}`, costs
  in dollars and optional) it shows those coins instead, led by the portfolio's worth, its day and
  its profit.
- **Rates**: the Central Bank of Russia's USD, EUR and CNY against the rouble, with the last 30
  published days.
- **GitHub**: today's and the year's contributions, the last 22 weeks of them and the latest three
  commits with their CI. `/userdata/open-cgs2/github.json` (`{"user": "…", "token": "…", "repos": ["…"]}`) sets
  them; a token counts private work and allows refreshes every 2 minutes.
- **Omniflow**: whether it is up with each dependency, who is online on the VPN now, and the
  dashboard's revenue and orders. It reads what panel fetches (below) under the names
  `omniflow_ready` (`/readyz`), `omniflow_health` (`/v1/admin/overview/health`) and
  `omniflow_dashboard` (`/v1/admin/overview/dashboard`), both with a bearer token, and `remnawave`
  (Remnawave's `/api/system/stats` with its API token).
- **Spotify**: the cover, track and progress with previous, play/pause and next (Premium). Create
  an app at developer.spotify.com with the redirect URI `http://127.0.0.1:8888/callback`, then run
  `scripts/spotify-auth.py CLIENT_ID --push` with the device connected.

- **Plug**: a Matter smart plug, paired from scratch over the CGS2's own Bluetooth: put the plug in
  pairing mode, type its 11-digit setup code on the page's keypad, and it gets the CGS2's own Wi-Fi.
  Then the page is one big button, with the power, voltage and current the plug measures under
  it. `plug` does it (below).

Each page keeps its last data in `/userdata/open-cgs2/cache`, so after a restart it shows at once
and is refreshed when the network is back.

On New Year's Eve the last ten seconds are counted down over everything and fireworks play
until 00:15 (the screen's night starts at 1 am that night); a tap ends them, and anything in
`/userdata/open-cgs2/fireworks` shows them at once.

`plug` is a small Matter controller in Rust. It speaks HCI to the Seekwave chip's character
devices itself and does the rest on its own (GATT, BTP, PASE, certificates for a fabric of its own,
CASE over Wi-Fi, mDNS). It runs as `plug serve` for the page and keeps its fabric in
`/userdata/open-cgs2/plug.json`; over adb it also takes
`plug scan | pair CODE | on | off | toggle | state | meter | unpair`, and `plug clusters` and
`plug read ENDPOINT CLUSTER ATTRIBUTE` to look inside a device.

**Bluetooth for everything else.** The stock kernel is built without Bluetooth, but it loads
modules and checks only their version string, so `scripts/build-bt-modules.sh` builds the stock
`bluetooth`, `hci_vhci`, `rfcomm` and `hidp` modules from Rockchip's 4.19 tree with the device's
own config (in Docker; `bundle.sh` takes them from `dist/bt`). `plug bridge`, running as
`btbridge`, connects the chip to `/dev/vhci`, so the chip is an ordinary `hci0` (its address is
the Wi-Fi MAC plus one) and the device's BlueZ works: `bluetoothctl`, `hciconfig`. The chip's own
kernel driver is not used. `plug pair` takes the chip from the bridge while it pairs and gives it
back. If loading the modules ever brings the kernel down, the next boot skips Bluetooth until
`/userdata/open-cgs2/bt-loading` is deleted. Logs: `/userdata/open-cgs2/bt.log`.

QML cannot send a cookie or every header, so panel fetches for it: `/userdata/open-cgs2/fetch.json`
names requests, `{"NAME": {"url": "https://…", "headers": {"Authorization": "Bearer …"}, "every":
60}}`, and each answer lands in `/run/open-cgs2/fetch/NAME.json`. The tokens stay in these files,
unless the control panel is set up: its server then keeps a copy of every setting, tokens included.

`ui/stock` stands in for what the stock app's C++ gave its QML: `Root.qml` runs the stock
`main.qml` with the objects it reads, `Qing/Snow` has the enums, and `OpenCgs2` has the readings
(from `/run/open-cgs2/sensors`), the hourly and daily history (from sensord's
`/userdata/open-cgs2/hourly`) and stubs for the rest. To try it on a computer:

```bash
cargo run -p stockui -- ../stock/QingSnow2App stock-ui
cp -R device/open-cgs2/ui/stock/. stock-ui/
qmlscene -I stock-ui stock-ui/Root.qml
```

## Get started

1. On the device: **Settings → About**, tap **Device Name** 7 times, then in **Developer options**
   turn on ADB. Connect it to Wi-Fi.
2. Download `cgs2` for your computer from [Releases](../../releases) and run it. It finds the device,
   asks a few questions and installs. On Windows, double-click `cgs2-windows-x86_64.exe`.
3. Restart the device when asked.

[Installing](docs/install.md) has the details, the command-line options and how to go back to
stock. [Configuration](docs/configuration.md) covers every setting, and [Hardware](docs/hardware.md)
describes the device and how open-cgs2 drives it.

Try the screen on your computer with the emulator:

```bash
python emulator/emulator.py
```

## Credits

- [ea/cgs2_decloud](https://github.com/ea/cgs2_decloud): getting a shell and taking the device off
  the cloud.
- [callumj/Qingping-Air-Monitor-2-Custom-Dash](https://github.com/callumj/Qingping-Air-Monitor-2-Custom-Dash):
  QML on the device's own Qt and EGLFS.
- Sensirion's VOC algorithm, which `sensord` implements with the stock app's tuning.

## License

[MIT](LICENSE)
