import { readFile } from "node:fs/promises";
// A stand-in for the panel's server and the device behind it, for developing the dashboard: the
// browser API of docs/panel.md with made-up live data. Password "demo".
//
//   node mock/server.mjs            the API on 127.0.0.1:4600
//   STATIC=out BASE_PATH=/cgs2 …    also serves the built dashboard, as the real server does
//
// POST /api/mock {"online": false} and the like (see `mock` below) stage situations.
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";

import { WebSocketServer } from "ws";

const PORT = Number(process.env.MOCK_PORT ?? 4600);
const BASE = (process.env.BASE_PATH ?? "").replace(/\/+$/, "");
const STATIC = process.env.STATIC;
const SESSION = "cgs2_mock=1";
const now = () => Date.now();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const wave = (t, period, phase = 0) => Math.sin((t / period + phase) * 2 * Math.PI);
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const round = (v, d = 0) => Number(v.toFixed(d));

// ---- Documents ----

const docs = {
  screen: { auto: true, level: 620, idle: 5, idle_charging: 0, night: { on: false, from: "00:00", to: "08:00" } },
  alarms: [
    {
      alarmId: 1,
      hour: 7,
      minute: 30,
      displayTime: "07:30",
      repeatDays: [1, 2, 3, 4, 5],
      onoff: true,
      delay: true,
      ringtoneKey: "0961bb77",
    },
    {
      alarmId: 2,
      hour: 10,
      minute: 0,
      displayTime: "10:00",
      repeatDays: [6, 7],
      onoff: true,
      delay: false,
      ringtoneKey: "3c1d9a20",
    },
    {
      alarmId: 3,
      hour: 22,
      minute: 45,
      displayTime: "22:45",
      repeatDays: [],
      onoff: false,
      delay: true,
      ringtoneKey: "77ab01ce",
    },
  ],
  sound: { alarm: 80, alert: 60, snooze_minutes: 9, swell_seconds: 15, voice: 60, voice_night: 20 },
  ventilation: { on: true, limit: 1000, rearm: 850, repeat_minutes: 45, quiet: { from: "00:00", to: "08:00" } },
  ui: {
    clock24: true,
    battery_percentage: true,
    pages: ["crypto", "rates", "github", "omniflow", "spotify", "plug"].map((id) => ({ id, on: id !== "omniflow" })),
    island: { update: true, alarm: true, music: true, co2: true },
  },
  market: {}, // Everything by default.
  portfolio: { BTC: { amount: 0.05, cost: 2400 }, ETH: 1.2 },
  location: { city: "Saint Petersburg", latitude: 59.9386, longitude: 30.3141 },
  github: { user: "octocat", token: "ghp_mock", repos: ["octocat/hello-world"] },
  spotify: { client_id: "", client_secret: "", refresh_token: "" },
  fetch: {
    omniflow_ready: { url: "https://example.com/readyz", headers: {}, every: 60 },
    remnawave: { url: "https://example.com/api/system/stats", headers: { Authorization: "Bearer mock" }, every: 30 },
  },
  config: {
    device: { name: "CGS2", area: "Кабинет" },
    mqtt: { host: "homeassistant.local", username: "cgs2", password: "mock" },
    particulate: { night: "22:00-08:30" },
  },
  calibration: { humidity_scale: 0.9, temperature_offset: 0, humidity_offset: 0 },
  system: {
    timezone: "Europe/Moscow",
    ntp_server: "",
    updates: { on: true, from: "" },
    perf_overlay: false,
    new_year: true,
  },
};
const meta = Object.fromEntries(Object.keys(docs).map((n) => [n, { rev: 1, synced: true, error: null }]));

const ptr = (path) => path.map((k) => `/${k.replaceAll("~", "~0").replaceAll("/", "~1")}`).join("");
const at = (v, path) => path.reduce((o, k) => o?.[k], v);
function secretPaths(name, v) {
  if (name === "github") return [["token"]];
  if (name === "spotify") return [["client_secret"], ["refresh_token"]];
  if (name === "config") return v.mqtt ? [["mqtt", "password"]] : [];
  if (name === "fetch")
    return Object.entries(v).flatMap(([n, r]) => Object.keys(r.headers ?? {}).map((h) => [n, "headers", h]));
  return [];
}
function mapSecrets(name, value, f) {
  const v = structuredClone(value);
  for (const path of secretPaths(name, v)) {
    const parent = at(v, path.slice(0, -1));
    const key = path.at(-1);
    if (key in parent) parent[key] = f(parent[key], path);
  }
  return v;
}
const shown = (name) => mapSecrets(name, docs[name], (s, path) => (s === "" ? "" : { $secret: ptr(path) }));
const wireDoc = (name) => ({ ...meta[name], value: shown(name) });

function invalid(name, v) {
  if (name === "ventilation" && v.rearm >= v.limit) return { error: "rearm must be below limit", path: "/rearm" };
  if (name === "screen" && !(v.level >= 20 && v.level <= 1000))
    return { error: "level must be 20 to 1000", path: "/level" };
  if (name === "alarms" && !Array.isArray(v)) return { error: "must be a list", path: "" };
  return null;
}

function putDoc(name, value) {
  const old = docs[name];
  docs[name] = mapSecrets(name, value, (s) => {
    if (typeof s === "string") return s;
    const path = s.$secret
      .split("/")
      .slice(1)
      .map((k) => k.replaceAll("~1", "/").replaceAll("~0", "~"));
    return at(old, path) ?? "";
  });
  meta[name] = { rev: meta[name].rev + 1, synced: false, error: null };
  broadcast({ type: "doc", name, doc: wireDoc(name) });
  addEvent("panel", name, null);
  if (online) setTimeout(() => ack(name), 700);
  return meta[name].rev;
}
function ack(name) {
  if (!online || meta[name].synced) return;
  meta[name].synced = true;
  broadcast({ type: "doc", name, doc: wireDoc(name) });
  if (name === "screen" && !docs.screen.auto) setState({ screen: { ...state.screen, level: docs.screen.level } });
}

// ---- The device ----

let online = true;
let seen = now();
let air = { co2: 690, target: 720 };
const networks = [
  ["Дом", -47, true],
  ["Дом 5G", -58, true],
  ["Keenetic-2291", -66, true],
  ["MTS_Router_8812", -71, true],
  ["Cafe Free", -79, false],
  ["DIRECT-hp LaserJet", -84, true],
];
const saved = new Set(["Дом", "Дом 5G"]);
let current = "Дом";
let wifiEvents = 0;
const wifiState = (extra = {}) => ({
  enabled: true,
  state: current ? "COMPLETED" : "DISCONNECTED",
  ssid: current,
  ip: current ? "192.168.1.42" : "",
  rssi: networks.find((n) => n[0] === current)?.[1] ?? null,
  secure: true,
  networks: networks.map(([ssid, rssi, secure]) => ({ ssid, rssi, secure, saved: saved.has(ssid) })),
  saved: [...saved],
  busy: null,
  event: state?.wifi?.event ?? null,
  ...extra,
});
let state = null;
state = {
  sensors: null,
  screen: { on: true, level: 620 },
  wifi: wifiState(),
  plug: { paired: true, name: "Smart Plug Mini", online: true, on: true, volts: 228.4, amps: 0.31, watts: 64.2 },
  update: null,
  system: {
    version: "1.8.2",
    uptime: 432_000,
    load: 0.42,
    memory: { total: 2_080_374_784, available: 1_310_720_000 },
    storage: { total: 5_905_580_032, free: 4_187_593_114 },
    kernel: "4.19.111",
    firmware: "4.3.6_0286",
    soc_temperature: 51.2,
  },
  ringtones: [
    ["0961bb77", "Morning Dew"],
    ["3c1d9a20", "Marimba"],
    ["77ab01ce", "Birdsong"],
    ["9e02f4b1", "Digital"],
    ["b81c6d35", "Harp"],
    ["c4478e90", "Temple Bell"],
    ["d2f0a7e6", "Sunrise"],
    ["e95b3318", "Classic"],
  ].map(([key, name]) => ({ key, name })),
};
function sensors() {
  const t = now() / 1000;
  air.co2 += (air.target - air.co2) * 0.12 + (Math.random() - 0.5) * 8;
  return {
    temperature: round(22.6 + wave(t, 900) * 0.4 + docs.calibration.temperature_offset, 1),
    humidity: round(
      clamp(
        41 * (docs.calibration.humidity_scale / 0.9) + wave(t, 700, 0.3) * 2 + docs.calibration.humidity_offset,
        0,
        100,
      ),
      1,
    ),
    co2: Math.round(air.co2),
    tvoc: Math.round(48 + wave(t, 400) * 9 + Math.random() * 3),
    illuminance: Math.round(180 + wave(t, 300) * 40),
    pm25: Math.round(4 + Math.random() * 2),
    pm10: Math.round(6 + Math.random() * 3),
    noise: Math.round(36 + Math.random() * 6),
    battery: 100,
    charging: true,
  };
}
state.sensors = sensors();

function setState(news) {
  Object.assign(state, news);
  broadcast({ type: "state", state: news });
}
function setOnline(on) {
  if (on === online) return;
  online = on;
  seen = now();
  broadcast({ type: "device", device: { online, seen } });
  addEvent(on ? "online" : "offline", null, null);
  if (on) Object.keys(docs).forEach((n, i) => setTimeout(() => ack(n), 400 + i * 120));
}
setInterval(() => {
  if (!online) return;
  seen = now();
  const news = { sensors: sensors() };
  if (state.plug.paired) {
    const watts = state.plug.on ? round(62 + wave(now() / 1000, 40) * 14 + Math.random() * 4, 1) : 0;
    news.plug = { ...state.plug, watts, amps: round(watts / 228, 2), volts: round(228 + Math.random() * 1.5, 1) };
  }
  setState(news);
}, 2000).unref();
setInterval(
  () =>
    online &&
    setState({
      system: { ...state.system, uptime: state.system.uptime + 30, load: round(0.3 + Math.random() * 0.5, 2) },
    }),
  30_000,
).unref();

async function update() {
  const base = { version: "1.9.0", from: "1.8.2" };
  const step = (state, progress) => setState({ update: { ...base, state, progress, at: Math.floor(now() / 1000) } });
  addEvent("update", null, "1.8.2 → 1.9.0");
  for (let p = 0; p <= 100; p += 8) {
    step("downloading", p);
    await wait(350);
  }
  for (let p = 0; p <= 100; p += 20) {
    step("installing", p);
    await wait(400);
  }
  step("restarting", 100);
  await wait(1500);
  setOnline(false);
  await wait(2500);
  state.system.version = "1.9.0";
  setOnline(true);
  setState({ system: state.system });
  step("done", 100);
}
async function connect(ssid, ok) {
  setState({ wifi: wifiState({ busy: ssid, state: "ASSOCIATING" }) });
  await wait(1800);
  if (ok) {
    current = ssid;
    saved.add(ssid);
  }
  setState({ wifi: wifiState({ busy: null, event: ok ? null : { kind: "password", ssid, n: ++wifiEvents } }) });
}
async function pair(code) {
  for (const pairing of [
    "Ищу розетку по Bluetooth",
    "Соединяюсь",
    "Проверяю код",
    "Передаю Wi-Fi",
    "Жду розетку в сети",
  ]) {
    setState({ plug: { paired: false, pairing } });
    await wait(1100);
  }
  if (code.endsWith("0")) setState({ plug: { paired: false, error: "Wrong setup code" } });
  else
    setState({
      plug: { paired: true, name: "Smart Plug Mini", online: true, on: false, volts: 228, amps: 0, watts: 0 },
    });
}
const LOG = {
  sensord: [
    "co2 712 ppm",
    "trh 22.61 °C 41.2 %",
    "pm fan on",
    "mqtt connected to homeassistant.local:1883",
    "WARN i2c retry on 0x44",
    "voc index 51",
  ],
  panel: [
    "screen lit: touch",
    "backlight 620",
    "fetch remnawave 200 in 182 ms",
    "ERROR fetch omniflow_ready: timed out",
    "server connected",
  ],
  screen: ["qml: page Clock", "fps 60 longest 18 ms", "qml: island co2", "WARN image cache miss"],
  supervisor: ["started sensord pid 412", "started panel pid 418", "started screen pid 431", "slot A marked good"],
  plug: ["CASE established", "OnOff on", "meter 64.2 W", "mDNS found 1 device"],
  bt: ["hci0 up", "bridge running"],
};
async function op(name, args) {
  await wait(250 + Math.random() * 250);
  switch (name) {
    case "screen":
      setState({ screen: { ...state.screen, on: args.on } });
      return null;
    case "plug":
      setState({ plug: { ...state.plug, on: args.on, watts: args.on ? 61 : 0 } });
      return null;
    case "plug_pair":
      void pair(String(args.code));
      return null;
    case "plug_unpair":
      setState({ plug: { paired: false } });
      return null;
    case "wifi_scan":
      await wait(900);
      setState({ wifi: wifiState() });
      return null;
    case "wifi_connect":
      void connect(args.ssid, args.psk !== "wrongpass");
      return null;
    case "wifi_select":
      void connect(args.ssid, true);
      return null;
    case "wifi_forget":
      saved.delete(args.ssid);
      if (current === args.ssid) current = "Дом 5G";
      setState({ wifi: wifiState({ event: { kind: "forgot", ssid: args.ssid, n: ++wifiEvents } }) });
      return null;
    case "update_check":
      void update();
      return null;
    case "reboot":
    case "poweroff":
      setTimeout(() => setOnline(false), 500);
      if (name === "reboot") setTimeout(() => setOnline(true), 7000);
      return null;
    case "logs": {
      const lines = LOG[args.name] ?? [];
      const n = Math.min(args.lines ?? 200, 1000);
      return {
        text: Array.from(
          { length: n },
          (_, i) =>
            `${new Date(now() - (n - i) * 7000).toISOString().slice(0, 19)} ${lines[(i * 7 + (i % 3)) % lines.length]}`,
        ).join("\n"),
      };
    }
    case "test_sound":
    case "stop_sound":
    case "fireworks":
    case "message":
    case "restart_screen":
    case "restart_sensors":
      return null;
    default:
      throw new Error(`unknown op ${name}`);
  }
}

// ---- Events and history ----

let eventId = 500;
const events = [];
function addEvent(kind, name, text, when = now()) {
  const event = { id: ++eventId, at: when, kind, name, text };
  events.unshift(event);
  if (when > now() - 1000) broadcast({ type: "event", event });
}
for (let i = 160; i > 0; i--) {
  const [kind, name, text] = [
    ["panel", "screen", null],
    ["device", "alarms", null],
    ["call", "plug", null],
    ["offline", null, null],
    ["online", null, null],
    ["call", "message", null],
    ["update", null, "1.8.1 → 1.8.2"],
    ["error", "fetch", "omniflow_ready: timed out"],
    ["panel", "ventilation", null],
    ["device", "ui", null],
  ][(i * 7) % 10];
  addEvent(kind, name, text, now() - i * 3_700_000);
}

function history(range) {
  const [span, step] = {
    "24h": [86400, 300],
    "7d": [7 * 86400, 1800],
    "30d": [30 * 86400, 3600],
    "1y": [365 * 86400, 21600],
  }[range] ?? [86400, 300];
  const end = Math.floor(now() / 1000 / step) * step;
  const rows = [];
  for (let t = end - span; t <= end; t += step) {
    const h = (((t / 3600 + 3) % 24) + 24) % 24;
    const home = h > 19 || h < 9 ? 1 : 0.35;
    const noise = wave(t, 7100) * 0.6 + wave(t, 31000, 0.2) * 0.4;
    const gap = t % 1_300_000 < 9000 && t % 1_300_000 >= 0;
    const co2 = 560 + home * 420 + noise * 170 + (h > 23 || h < 7 ? 160 : 0);
    rows.push(
      gap
        ? [t, ...Array(8).fill(null)]
        : [
            t,
            round(22.4 + wave(t, 86400, 0.35) * 1.3 + noise * 0.4 + wave(t, 31_536_000, 0.3) * 1.6, 2),
            round(41 + wave(t, 86400) * 4 + noise * 2 + wave(t, 31_536_000, 0.6) * 9, 1),
            Math.round(co2),
            Math.round(55 + noise * 22 + home * 8),
            Math.round(h > 8 && h < 21 ? 240 + noise * 90 : 4),
            h > 22 || h < 8.5 ? null : round(clamp(6 + noise * 7, 1, 80), 1),
            h > 22 || h < 8.5 ? null : round(clamp(10 + noise * 9, 1, 90), 1),
            Math.round(34 + (1 - home) * 6 + noise * 5),
          ],
    );
  }
  return {
    step,
    columns: ["time", "temperature", "humidity", "co2", "tvoc", "illuminance", "pm25", "pm10", "noise"],
    rows,
  };
}

// ---- HTTP ----

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".txt": "text/plain",
  ".webmanifest": "application/manifest+json",
};
let tries = 0;

const server = createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  let path = url.pathname;
  if (BASE && path.startsWith(`${BASE}/`)) path = path.slice(BASE.length);
  const send = (status, body, headers = {}) => {
    res.writeHead(status, { "Content-Type": "application/json", ...headers });
    res.end(body === undefined ? undefined : JSON.stringify(body));
  };
  if (!path.startsWith("/api/")) return file(path, res);
  path = path.replace(/\/$/, "");
  const signedIn = (req.headers.cookie ?? "").includes(SESSION);
  let body = {};
  if (req.method !== "GET") {
    if (!req.headers["content-type"]?.startsWith("application/json")) return send(415, { error: "JSON only" });
    let text = "";
    for await (const chunk of req) text += chunk;
    try {
      body = JSON.parse(text || "{}");
    } catch {
      return send(400, { error: "bad JSON" });
    }
  }
  if (path === "/api/login") {
    await wait(500);
    if (tries >= 5) {
      setTimeout(() => (tries = 0), 15_000).unref();
      return send(429, { error: "Too many tries" }, { "Retry-After": "15" });
    }
    if (body.password !== "demo") {
      tries += 1;
      return send(401, { error: "Wrong password" });
    }
    tries = 0;
    return send(204, undefined, { "Set-Cookie": `${SESSION}; HttpOnly; SameSite=Strict; Path=/` });
  }
  if (path === "/api/mock") return send(200, mock(body));
  if (!signedIn) return send(401, { error: "Sign in" });
  if (path === "/api/logout") return send(204, undefined, { "Set-Cookie": "cgs2_mock=; Max-Age=0; Path=/" });
  if (path === "/api/me") return send(204);
  if (path === "/api/history") return send(200, history(url.searchParams.get("range")));
  if (path === "/api/events") {
    const before = Number(url.searchParams.get("before") ?? Infinity);
    return send(200, { events: events.filter((e) => e.id < before).slice(0, 50) });
  }
  if (path === "/api/spotify/login") {
    putDoc("spotify", { ...shown("spotify"), refresh_token: "mock" });
    return send(302, undefined, { Location: `${BASE}/integrations/?spotify=ok` });
  }
  if (path === "/api/call") {
    if (!online) return send(504, { error: "The device is away" });
    try {
      const value = await op(body.op, body.args ?? {});
      if (body.op !== "logs") addEvent("call", body.op, null);
      return send(200, { value });
    } catch (e) {
      return send(502, { error: e.message });
    }
  }
  const doc = /^\/api\/docs\/(\w+)$/.exec(path)?.[1];
  if (doc && docs[doc] && req.method === "PUT") {
    await wait(200);
    const bad = invalid(doc, body.value);
    return bad ? send(400, bad) : send(200, { rev: putDoc(doc, body.value) });
  }
  return send(404, { error: "Not found" });
});

function mock(b) {
  if ("online" in b) setOnline(b.online);
  if ("co2" in b) {
    air.co2 = air.target = b.co2;
    setState({ sensors: sensors() });
  }
  if ("state" in b) setState(b.state);
  if ("doc" in b) {
    docs[b.doc] = b.value;
    meta[b.doc] = { rev: meta[b.doc].rev + 1, synced: true, error: b.error ?? null };
    broadcast({ type: "doc", name: b.doc, doc: wireDoc(b.doc) });
    addEvent("device", b.doc, null);
  }
  if (b.drop) for (const c of wss.clients) c.terminate();
  return { online, docs };
}

async function file(path, res) {
  if (!STATIC) {
    res.writeHead(404);
    return res.end("The API only; the dashboard is on next dev's port");
  }
  const clean = normalize(decodeURIComponent(path)).replace(/^(\.\.[/\\])+/, "");
  for (const [name, status] of [
    [clean.endsWith("/") ? `${clean}index.html` : clean, 200],
    ["404.html", 404],
  ]) {
    try {
      const data = await readFile(join(STATIC, name));
      res.writeHead(status, { "Content-Type": TYPES[extname(name)] ?? "application/octet-stream" });
      return res.end(data);
    } catch {
      /* The next one. */
    }
  }
  res.writeHead(404);
  res.end();
}

const wss = new WebSocketServer({ noServer: true });
function broadcast(message) {
  const text = JSON.stringify(message);
  for (const c of wss?.clients ?? []) c.send(text);
}
server.on("upgrade", (req, socket, head) => {
  if (
    !new URL(req.url, "http://x").pathname.replace(/\/$/, "").endsWith("/api/ws") ||
    !(req.headers.cookie ?? "").includes(SESSION)
  ) {
    return socket.end("HTTP/1.1 401 Unauthorized\r\n\r\n");
  }
  wss.handleUpgrade(req, socket, head, (ws) => {
    ws.send(
      JSON.stringify({
        type: "snapshot",
        device: { online, seen },
        docs: Object.fromEntries(Object.keys(docs).map((n) => [n, wireDoc(n)])),
        state,
      }),
    );
  });
});
server.listen(PORT, "127.0.0.1", () => console.log(`Mock API on http://127.0.0.1:${PORT}${BASE}, password "demo"`));
