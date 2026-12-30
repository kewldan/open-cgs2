# Configuration

Everything lives in one file on the device, `/userdata/open-cgs2/config.json`, read by the sensor
daemon (`sensord`). The installer writes it; `cgs2 config HOST` asks again, and
`cgs2 config HOST config.json` pushes your own. Every key is optional.

```json
{
  "device": {"name": "Living Room", "area": "Living Room"},
  "mqtt": {"host": "homeassistant.local", "username": "cgs2", "password": "<password>"},
  "calibration": {"humidity_scale": 0.9, "temperature_offset": 0, "humidity_offset": 0},
  "particulate": {"night": "22:00-08:30"}
}
```

## Device

| Key | Default | |
|---|---|---|
| `device.name` | `CGS2` | Used for the Home Assistant device and its entity IDs (`sensor.<name>_co2`). |
| `device.area` | | Suggested area for the Home Assistant device. |

## Home Assistant

| Key | |
|---|---|
| `mqtt.host`, `port` (1883, or 8883 with `tls`), `username`, `password`, `tls`, `ca` | The broker Home Assistant's MQTT integration uses. `sensord` publishes the readings there with MQTT discovery: temperature, humidity, CO₂, eTVOC, PM2.5, PM10, illuminance, noise, battery and charging, every `mqtt.interval` seconds (15). `mqtt.discovery_prefix` is `homeassistant` by default. `tls: true` connects with TLS, so the password is not sent in the clear; `ca` is a PEM file of the CA for a broker with its own certificate. |

Without `mqtt`, Home Assistant gets no readings.

## Calibration

| Key | Default | |
|---|---|---|
| `calibration.humidity_scale` | `0.9` | Applied to the raw humidity before it is corrected for the case's heat. Next to other monitors, two units read about 10% too much water vapour without it. |
| `calibration.temperature_offset` | `0` | °C added to the temperature. |
| `calibration.humidity_offset` | `0` | Points added to the humidity. |

`/userdata/open-cgs2/calibration.json`, with the same keys, wins over config.json. The CO₂ sensor
calibrates itself against the lowest level it sees each week.

| Key | Default | |
|---|---|---|
| `particulate.night` | `22:00-08:30` | When the particulate sensor (and its fan) is off. |

## Screen

`panel` keeps the backlight: it follows the room's light, the power key switches the screen, and
holding the key for 1.5 s powers the device off. `/userdata/open-cgs2/screen.json`, which the
screen's Settings → Screen pages write and `panel` reads again when it changes, changes that:

| Key | Default | |
|---|---|---|
| `auto` | `true` | Follow the room's light; `false` keeps `level`. |
| `level` | `500` | Backlight level, 20 to 1000. |
| `idle` | `5` | Minutes without a touch before the screen turns off on battery; `0` keeps it on. |
| `idle_charging` | `0` | The same on the charger. |
| `night` | `{"on": false, "from": "00:00", "to": "08:00"}` | When the screen goes off by itself. |

## Voice

A tap on the page dots, or a long press on the island, and then for example:

| | |
|---|---|
| Plug | «включи розетку», «выключи розетку» |
| Alarms | «поставь будильник на семь тридцать», «разбуди в полвосьмого», «разбуди через 20 минут», «поставь будильник по будням на восемь», «выключи будильник» (the one that would ring next) |
| Spotify | «следующий трек», «предыдущий трек», «пауза», «продолжи музыку» |
| Brightness | «ярче», «темнее», «яркость 50 процентов», «включи автояркость» |
| Questions | «какая температура», «какая влажность», «какой CO2», «как воздух», «какая погода», «который час» |
| Its own voice | «говори громче», «говори тише», «отвечай молча», «отвечай вслух» |
| Pages | «открой погоду», «открой розетку», «открой Spotify», «открой крипту», «открой курсы», «открой настройки» |

The plug and the alarms go only by their own words, never by a guess. Delete
`/opt/open-cgs2/voice-model` to turn voice off; its log is `/userdata/open-cgs2/voice.log`, without
what was said.

Questions, alarms and what went wrong are answered aloud, if `scripts/voice-speech.sh` was run before
`scripts/bundle.sh`. The rest is silent: the plug, the brightness, tracks and pages answer for
themselves. How loud is in `/userdata/open-cgs2/sound.json`, 0 to 100, where 0 is silent:

| Key | Default | |
|---|---|---|
| `voice` | `60` | Spoken answers; 0 also by night. |
| `voice_night` | `20` | The same in the quiet hours of `ventilation.json`, 00:00 to 08:00 unless set. |

An alarm that rings cuts an answer short.

## The control panel

[The control panel](panel.md) sets everything here, and the files of the pages, from a browser. The
device looks for `/userdata/open-cgs2/server.json`, `{"url": "https://HOST", "token": "…"}`.

## Alarms from a phone

Settings → Phone shows a QR code. It opens the alarms' page, which the device serves itself on port
80, for a phone on the same network. The link carries a key, kept in `/userdata/open-cgs2/web-key`:
whoever has the link can change the alarms. Delete the file and restart the device for a new one. The
page is plain HTTP, so do not forward its port to the internet. It moves with the device's address:
reserve one in the router to keep a bookmark working.

### From anywhere

With a server of your own the same page works outside the home network: `relay` runs there behind a
reverse proxy that does the TLS, the device keeps a connection out to it, and no port opens at home.
The relay stores nothing and passes on only requests with the QR code's key, which the device checks
again. Build it with
`cargo build --release --target x86_64-unknown-linux-musl -p relay`, put the binary next to
`relay/Dockerfile` and `relay/compose.yaml` (for a Traefik that reads Docker labels) with a `.env`
of `RELAY_HOST` and a random `RELAY_TOKEN` of 32 characters or more, and run `docker compose up -d
--build`. Then give the device `/userdata/open-cgs2/relay.json` (mode 600), which it picks up
without a restart:

```json
{"url": "https://example.com/cgs2/", "token": "RELAY_TOKEN"}
```

Settings → Phone then shows the relay's QR code; a tap on it switches to the home network's.
