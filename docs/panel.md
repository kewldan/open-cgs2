# The control panel

`server/` (Rust: axum, SQLite) keeps every setting of the device and serves `dashboard/` (Next.js,
exported to static files). The device's `panel` calls out to it over a WebSocket, so no port opens
at home. One user, one device. This file is the contract between the three.

    browser ── HTTPS, cookie ──> server <── WSS, bearer token ── panel (on the device) ── files ── QML, sensord

## Documents

A setting belongs to a document: a JSON value with a name and a revision (`rev`, a rising integer
the server gives). Every key is optional on the wire and falls back to the default shown.

| Name | Value |
|---|---|
| `screen` | `{"auto": true, "level": 500, "idle": 5, "idle_charging": 0, "night": {"on": false, "from": "00:00", "to": "08:00"}}`; level 20–1000; idle in minutes, one of 0 (never), 1, 5, 10, 15, 30 |
| `alarms` | `[{"alarmId": 1, "hour": 7, "minute": 30, "displayTime": "07:30", "repeatDays": [1,2,3,4,5], "onoff": true, "delay": true, "ringtoneKey": "0961bb77"}]`; days 1 Monday – 7 Sunday, empty: once; `delay`: "Later" is offered; ids are unique and ≥ 1 |
| `sound` | `{"alarm": 100, "alert": 60, "snooze_minutes": 9, "swell_seconds": 15, "voice": 60, "voice_night": 20}`; volumes 0–100, snooze 1–60, swell 0–120; `voice`: spoken answers, 0 is silent, `voice_night`: in the quiet hours of `ventilation` |
| `ventilation` | `{"on": true, "limit": 1000, "rearm": 850, "repeat_minutes": 45, "quiet": {"from": "00:00", "to": "08:00"}}`; the "Open a window" alert, ppm; rearm < limit |
| `ui` | `{"clock24": true, "battery_percentage": true, "pages": [{"id": "crypto", "on": true}, …], "island": {"update": true, "alarm": true, "music": true, "co2": true}}`; page ids `crypto`, `rates`, `github`, `omniflow`, `spotify`, `plug`, in the order shown after the stock pages |
| `market` | `{"coins": [{"symbol": "BTC", "pair": "BTCUSDT", "name": "Bitcoin"}, …], "currencies": [{"code": "USD", "name": "US Dollar"}, …]}`; 1–6 of each, the first shown big; currencies by the Bank of Russia's codes |
| `portfolio` | `{"BTC": {"amount": 0.05, "cost": 2400}}`; cost in dollars, optional; a plain number is an amount |
| `location` | `{"city": "Saint Petersburg", "latitude": 59.9386, "longitude": 30.3141}` |
| `github` | `{"user": "", "token": SECRET, "repos": []}`; up to 3 repos |
| `spotify` | `{"client_id": "", "client_secret": SECRET, "refresh_token": SECRET}` |
| `fetch` | `{"NAME": {"url": "https://…", "headers": {"Authorization": SECRET}, "every": 60}}`; NAME `[A-Za-z0-9_-]+`, every ≥ 15 s, every header value is a secret |
| `config` | `{"device": {"name": "CGS2", "area": ""}, "mqtt": null or {"host": "", "port": 1883, "username": "", "password": SECRET, "tls": false, "ca": "", "interval": 15, "discovery_prefix": "homeassistant"}, "particulate": {"night": "22:00-08:30"}}`; applying it restarts sensord |
| `calibration` | `{"humidity_scale": 0.9, "temperature_offset": 0, "humidity_offset": 0}`; 0.5–1.5, ±10 °C, ±20 points |
| `system` | `{"timezone": "Europe/Moscow", "ntp_server": "", "updates": {"on": true, "from": ""}, "perf_overlay": false, "new_year": true}`; from is `OWNER/REPO TAG`, empty: the release's own. A new timezone restarts the screen, sensord and `panel`, so the device is away for some seconds after its ack |

## Device ⇄ server

`GET /api/device/ws` with `Authorization: Bearer DEVICE_TOKEN`, JSON text messages with a `type`. On
the device, `/userdata/open-cgs2/server.json` (mode 600) holds `{"url": "https://HOST[/PATH]",
"token": "…"}`.

Device to server:

- `{"type": "hello", "proto": 1, "docs": {NAME: {"rev": 12, "dirty": false, "value": …}}}`, first and
  once. `rev` is the last one the device applied (0: never), `dirty` whether its value has changed
  since. All documents are sent.
- `{"type": "doc", "name", "value"}`: changed on the device itself.
- `{"type": "ack", "name", "rev"}` or `{…, "error": "why"}`: a `set` was applied or refused.
- `{"type": "state", …}`: any of the keys below; each replaces the last one of its name.
- `{"type": "result", "id", "ok": true, "value": …}` or `{"id", "ok": false, "error": "…"}`.

Server to device:

- `{"type": "set", "name", "rev", "value"}`
- `{"type": "synced", "name", "rev"}`: the server took the device's value (from `hello` or `doc`) as `rev`.
- `{"type": "call", "id", "op", "args": {}}`: answered with a `result` within 40 s.
- `{"type": "watch", "on": true}`: someone has the dashboard open: send readings every 2 s rather
  than every 30 s. Also sent after `hello`.

The server pings every 20 s; either end drops a connection silent for 60 s.

On `hello`, for each document: the server has none → takes the device's; `dirty` and the server's
revision equals the device's → takes the device's; the revisions differ → sends its own (`set`, the server wins); same and
clean → nothing. A document changed on both ends while apart is the server's.

State keys:

- `sensors`: `{"temperature", "humidity", "co2", "tvoc", "illuminance", "pm25", "pm10", "noise", "battery", "charging"}`, any may be null
- `screen`: `{"on": true, "level": 500}`
- `wifi`: `{"enabled", "state", "ssid", "ip", "rssi", "secure", "networks": [{"ssid", "rssi", "secure", "saved"}], "saved": ["…"], "busy": null, "event": {"kind", "ssid", "n"}}`; `state` is wpa_supplicant's (`COMPLETED` is connected), `event.kind` one of password, timeout, failed, forgot, forget-failed
- `plug`: `{"paired": true, "name", "online", "on", "volts", "amps", "watts"}`, or `{"paired": false, "pairing": "progress text"}` / `{"paired": false, "error": "…"}`
- `update`: `{"state": "downloading|installing|restarting|done|failed", "version", "from", "progress": 0–100, "at": seconds}` or null
- `system`: `{"version", "uptime": s, "load": 0.4, "memory": {"total", "available"}, "storage": {"total", "free"} (bytes), "kernel", "firmware", "soc_temperature": °C or null}`
- `ringtones`: `[{"key", "name"}]`

Operations (`op`, `args`):

| | |
|---|---|
| `screen` `{"on": bool}` | Switches the screen. |
| `reboot`, `poweroff`, `restart_screen`, `restart_sensors` | The result comes before it happens. |
| `update_check` | Looks for an update now. |
| `test_sound` `{"kind": "alarm", "alert" or "voice", "ringtone": key}` | Plays once at that volume, or says a line; `stop_sound` stops it. |
| `fireworks` `{"on": bool}` | Shows the New Year's fireworks now. |
| `message` `{"text": "…", "seconds": 15}` | Shows a message on the screen, lighting it; 1–200 characters, 3–600 s. |
| `wifi_scan`, `wifi_connect` `{"ssid", "psk", "key": "WPA2"}`, `wifi_select` `{"ssid"}`, `wifi_forget` `{"ssid"}` | As in `panel/src/wifi.rs`; the outcome arrives in the `wifi` state. |
| `plug` `{"on": bool}`, `plug_pair` `{"code"}`, `plug_unpair` | The outcome arrives in the `plug` state. |
| `logs` `{"name": "supervisor\|sensord\|panel\|screen\|plug\|bt", "lines": 200}` | `{"text": "…"}`, at most 128 KiB, secrets never logged. |
| `history` `{"since": seconds}` | `{"columns": ["time", "temp", …], "rows": [[…]]}`: sensord's hourly rows (`hourly/YEAR.csv`) since then. |

## Browser ⇄ server

All under `/api`, JSON, with a session cookie (`HttpOnly`, `SameSite=Strict`); 401 without one. A
write needs `Content-Type: application/json`.

| | |
|---|---|
| `POST /api/login` `{"password"}` | 204 and the cookie; 401; 429 with `Retry-After` after too many tries. |
| `POST /api/logout`, `GET /api/me` | 204. |
| `PUT /api/docs/NAME` `{"value": …}` | `{"rev"}`; 400 `{"error", "path"}` when invalid. Works while the device is away. |
| `POST /api/call` `{"op", "args"}` | `{"value": …}`; 502 `{"error"}` when the device refused, 504 when it is away. |
| `GET /api/history?range=24h\|7d\|30d\|1y` | `{"step": s, "columns": ["time", "temperature", "humidity", "co2", "tvoc", "illuminance", "pm25", "pm10", "noise"], "rows": [[…]]}`, nulls for gaps. |
| `GET /api/events?before=ID` | `{"events": [{"id", "at": ms, "kind": "online\|offline\|panel\|device\|call\|update\|error", "name": document or op, "text"}]}`, newest first, 50 at a time. |
| `GET /api/spotify/login` | Redirects to Spotify; `…/callback` stores the refresh token in `spotify` and returns to `BASE/integrations/?spotify=ok` or `=error`. |
| `GET /api/ws` | WebSocket, below. |

To the browser: `{"type": "snapshot", "device": {"online", "seen": ms or null}, "docs": {NAME: {"rev",
"synced": bool, "error": null or text, "value"}}, "state": {…}}` first, then `{"type": "device",
"device"}`, `{"type": "doc", "name", "doc"}`, `{"type": "state", "state": {changed keys}}` and
`{"type": "event", "event"}`. The browser sends nothing. `synced` is false until the device has
acknowledged the revision.

**Secrets** never reach the browser: a set one arrives as `{"$secret": "/headers/…"}` (a pointer to
where it is in the stored document), an unset one as `""`. Sending that object back keeps the value,
also under a renamed key; a string replaces it; `""` clears it.

The dashboard is static files under `BASE_PATH` (default none). The server answers with and without
the prefix, so a proxy may strip it.

## Running it

On a server with Docker and a Traefik that reads Docker labels (another proxy works as well: pass
WebSockets on and set `X-Forwarded-For` and `X-Forwarded-Proto`):

1. Next to `server/compose.yaml`, a `.env` (mode 600) with `PANEL_HOST`, `PANEL_PASSWORD` (10
   characters or more) and `DEVICE_TOKEN` (`openssl rand -hex 32`); `PANEL_PATH=/panel` puts it
   under a path.
2. `docker compose up -d --build` in `server/`.
3. On the device, `/userdata/open-cgs2/server.json` (mode 600) with `{"url": "https://HOST[/PATH]",
   "token": "DEVICE_TOKEN"}`. It is picked up without a restart, and the first connection takes the
   settings the device has.

The database, in the `data` volume, holds the settings with their tokens and passwords (Wi-Fi's
pass through and are not kept): guard it and its backups as you would those. For Spotify's sign-in,
add `https://HOST[/PATH]/api/spotify/callback` to the app's redirect URIs.

To work on it without a device or a server:

```bash
(cd dashboard && bun install && bun run build)
PANEL_PASSWORD=demo-password DEVICE_TOKEN=$(printf 'd%.0s' $(seq 32)) LISTEN=127.0.0.1:8080 cargo run -p server
python3 scripts/sim-device.py --url http://127.0.0.1:8080 --token $(printf 'd%.0s' $(seq 32))
```
