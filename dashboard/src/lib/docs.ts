// The documents of docs/panel.md: their types, defaults and limits.
import { isObject } from "./merge";
import { asSecret, type Secret } from "./secrets";
import { formatRange, parseRange, parseTime, type Range } from "./time";

export interface ScreenDoc {
  auto: boolean;
  level: number;
  idle: number;
  idle_charging: number;
  night: Range & { on: boolean };
}
export interface Alarm {
  alarmId: number;
  hour: number;
  minute: number;
  displayTime: string;
  repeatDays: number[];
  onoff: boolean;
  delay: boolean;
  ringtoneKey: string;
}
export interface SoundDoc {
  alarm: number;
  alert: number;
  snooze_minutes: number;
  swell_seconds: number;
  /** How loud answers are spoken, 0 is silent, and the same in the quiet hours. */
  voice: number;
  voice_night: number;
}
export interface VentilationDoc {
  on: boolean;
  limit: number;
  rearm: number;
  repeat_minutes: number;
  quiet: Range;
}
export const PAGE_IDS = ["crypto", "rates", "github", "omniflow", "spotify", "plug"] as const;
export type PageId = (typeof PAGE_IDS)[number];
export const ISLAND_KEYS = ["update", "alarm", "music", "co2"] as const;
export type IslandKey = (typeof ISLAND_KEYS)[number];
export interface UiDoc {
  clock24: boolean;
  battery_percentage: boolean;
  pages: { id: PageId; on: boolean }[];
  island: Record<IslandKey, boolean>;
}
export interface Coin {
  symbol: string;
  pair: string;
  name: string;
}
export interface Currency {
  code: string;
  name: string;
}
export interface MarketDoc {
  coins: Coin[];
  currencies: Currency[];
}
export type PortfolioDoc = Record<string, { amount: number; cost?: number }>;
export interface LocationDoc {
  city: string;
  latitude: number;
  longitude: number;
}
export interface GithubDoc {
  user: string;
  token: Secret;
  repos: string[];
}
export interface SpotifyDoc {
  client_id: string;
  client_secret: Secret;
  refresh_token: Secret;
}
export interface FetchRequest {
  url: string;
  headers: Record<string, Secret>;
  every: number;
}
export type FetchDoc = Record<string, FetchRequest>;
export interface Mqtt {
  host: string;
  port: number;
  username: string;
  password: Secret;
  tls: boolean;
  ca: string;
  interval: number;
  discovery_prefix: string;
}
export interface ConfigDoc {
  device: { name: string; area: string };
  mqtt: Mqtt | null;
  particulate: { night: string };
}
export interface CalibrationDoc {
  humidity_scale: number;
  temperature_offset: number;
  humidity_offset: number;
}
export interface SystemDoc {
  timezone: string;
  ntp_server: string;
  updates: { on: boolean; from: string };
  perf_overlay: boolean;
  new_year: boolean;
}

export interface Docs {
  screen: ScreenDoc;
  alarms: Alarm[];
  sound: SoundDoc;
  ventilation: VentilationDoc;
  ui: UiDoc;
  market: MarketDoc;
  portfolio: PortfolioDoc;
  location: LocationDoc;
  github: GithubDoc;
  spotify: SpotifyDoc;
  fetch: FetchDoc;
  config: ConfigDoc;
  calibration: CalibrationDoc;
  system: SystemDoc;
}
export type DocName = keyof Docs;

export const DOC_TITLES: Record<DocName, string> = {
  screen: "Экран",
  alarms: "Будильники",
  sound: "Звук",
  ventilation: "Проветривание",
  ui: "Страницы и остров",
  market: "Курсы",
  portfolio: "Портфель",
  location: "Место",
  github: "GitHub",
  spotify: "Spotify",
  fetch: "Запросы",
  config: "Устройство и MQTT",
  calibration: "Калибровка",
  system: "Система",
};
export const DOC_NAMES = Object.keys(DOC_TITLES) as DocName[];

export const IDLE_CHOICES = [0, 1, 5, 10, 15, 30];
export const DEFAULT_RINGTONE = "0961bb77";
export const MQTT_DEFAULT: Mqtt = {
  host: "",
  port: 1883,
  username: "",
  password: "",
  tls: false,
  ca: "",
  interval: 15,
  discovery_prefix: "homeassistant",
};
const COINS: Coin[] = [
  { symbol: "BTC", pair: "BTCUSDT", name: "Bitcoin" },
  { symbol: "ETH", pair: "ETHUSDT", name: "Ethereum" },
  { symbol: "SOL", pair: "SOLUSDT", name: "Solana" },
];
const CURRENCIES: Currency[] = [
  { code: "USD", name: "US Dollar" },
  { code: "EUR", name: "Euro" },
  { code: "CNY", name: "Chinese Yuan" },
];

type Obj = Record<string, unknown>;
const obj = (v: unknown): Obj => (isObject(v) ? v : {});
const bool = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : d);
const str = (v: unknown, d = "") => (typeof v === "string" ? v : d);
const num = (v: unknown, d: number, min = -Infinity, max = Infinity) =>
  typeof v === "number" && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : d;
const int = (v: unknown, d: number, min?: number, max?: number) => Math.round(num(v, d, min, max));
const time = (v: unknown, d: string) => (parseTime(v) === null ? d : (v as string));
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const range = (v: unknown, from: string, to: string): Range => ({
  from: time(obj(v).from, from),
  to: time(obj(v).to, to),
});
const idle = (v: unknown, d: number) => (IDLE_CHOICES.includes(v as number) ? (v as number) : d);

export const displayTime = (hour: number, minute: number) =>
  `${String(hour).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;

// Unknown keys are kept, so that a newer device or server loses nothing here.
const NORMALISE: { [N in DocName]: (v: unknown) => Docs[N] } = {
  screen: (v) => {
    const o = obj(v);
    return {
      ...o,
      auto: bool(o.auto, true),
      level: int(o.level, 500, 20, 1000),
      idle: idle(o.idle, 5),
      idle_charging: idle(o.idle_charging, 0),
      night: { ...obj(o.night), on: bool(obj(o.night).on, false), ...range(o.night, "00:00", "08:00") },
    };
  },
  alarms: (v) => {
    const used = new Set<number>();
    return list(v)
      .filter(isObject)
      .map((a) => {
        let id = int(a.alarmId, 0);
        while (id < 1 || used.has(id)) id = Math.max(0, ...used) + 1;
        used.add(id);
        const [hour, minute] = [int(a.hour, 7, 0, 23), int(a.minute, 0, 0, 59)];
        const days = [
          ...new Set(
            list(a.repeatDays).filter(
              (d): d is number => Number.isInteger(d) && (d as number) >= 1 && (d as number) <= 7,
            ),
          ),
        ];
        return {
          ...a,
          alarmId: id,
          hour,
          minute,
          displayTime: displayTime(hour, minute),
          repeatDays: days.sort((x, y) => x - y),
          onoff: bool(a.onoff, true),
          delay: bool(a.delay, true),
          ringtoneKey: str(a.ringtoneKey, DEFAULT_RINGTONE),
        };
      });
  },
  sound: (v) => {
    const o = obj(v);
    return {
      ...o,
      alarm: int(o.alarm, 100, 0, 100),
      alert: int(o.alert, 60, 0, 100),
      snooze_minutes: int(o.snooze_minutes, 9, 1, 60),
      swell_seconds: int(o.swell_seconds, 15, 0, 120),
      voice: int(o.voice, 60, 0, 100),
      voice_night: int(o.voice_night, 20, 0, 100),
    };
  },
  ventilation: (v) => {
    const o = obj(v);
    return {
      ...o,
      on: bool(o.on, true),
      limit: int(o.limit, 1000),
      rearm: int(o.rearm, 850),
      repeat_minutes: int(o.repeat_minutes, 45, 1),
      quiet: range(o.quiet, "00:00", "08:00"),
    };
  },
  ui: (v) => {
    const o = obj(v);
    const pages: UiDoc["pages"] = [];
    for (const p of list(o.pages).filter(isObject)) {
      const id = PAGE_IDS.find((x) => x === p.id);
      if (id && !pages.some((x) => x.id === id)) pages.push({ id, on: bool(p.on, true) });
    }
    for (const id of PAGE_IDS) if (!pages.some((x) => x.id === id)) pages.push({ id, on: true });
    const island = obj(o.island);
    return {
      ...o,
      clock24: bool(o.clock24, true),
      battery_percentage: bool(o.battery_percentage, true),
      pages,
      island: {
        ...island,
        update: bool(island.update, true),
        alarm: bool(island.alarm, true),
        music: bool(island.music, true),
        co2: bool(island.co2, true),
      },
    };
  },
  market: (v) => {
    const o = obj(v);
    const coins = list(o.coins)
      .filter(isObject)
      .filter((c) => str(c.symbol))
      .slice(0, 6)
      .map((c) => ({
        symbol: str(c.symbol),
        pair: str(c.pair, `${str(c.symbol)}USDT`),
        name: str(c.name, str(c.symbol)),
      }));
    const currencies = list(o.currencies)
      .filter(isObject)
      .filter((c) => str(c.code))
      .slice(0, 6)
      .map((c) => ({ code: str(c.code), name: str(c.name, str(c.code)) }));
    return { ...o, coins: coins.length ? coins : COINS, currencies: currencies.length ? currencies : CURRENCIES };
  },
  portfolio: (v) =>
    Object.fromEntries(
      Object.entries(obj(v)).map(([k, p]) => {
        if (typeof p === "number") return [k, { amount: p }];
        const o = obj(p);
        return [k, { amount: num(o.amount, 0, 0), ...(typeof o.cost === "number" ? { cost: num(o.cost, 0, 0) } : {}) }];
      }),
    ),
  location: (v) => {
    const o = obj(v);
    return {
      ...o,
      city: str(o.city, "Saint Petersburg"),
      latitude: num(o.latitude, 59.9386, -90, 90),
      longitude: num(o.longitude, 30.3141, -180, 180),
    };
  },
  github: (v) => {
    const o = obj(v);
    return {
      ...o,
      user: str(o.user),
      token: asSecret(o.token),
      repos: list(o.repos)
        .filter((r): r is string => typeof r === "string")
        .slice(0, 3),
    };
  },
  spotify: (v) => {
    const o = obj(v);
    return {
      ...o,
      client_id: str(o.client_id),
      client_secret: asSecret(o.client_secret),
      refresh_token: asSecret(o.refresh_token),
    };
  },
  fetch: (v) =>
    Object.fromEntries(
      Object.entries(obj(v))
        .filter(([, r]) => isObject(r))
        .map(([k, r]) => {
          const o = obj(r);
          return [
            k,
            {
              ...o,
              url: str(o.url),
              headers: Object.fromEntries(Object.entries(obj(o.headers)).map(([h, s]) => [h, asSecret(s)])),
              every: int(o.every, 60, 15),
            },
          ];
        }),
    ),
  config: (v) => {
    const o = obj(v);
    const [d, m, p] = [obj(o.device), o.mqtt, obj(o.particulate)];
    return {
      ...o,
      device: { ...d, name: str(d.name, "CGS2"), area: str(d.area) },
      mqtt: isObject(m)
        ? {
            ...m,
            host: str(m.host),
            port: int(m.port, m.tls === true ? 8883 : 1883, 1, 65535),
            username: str(m.username),
            password: asSecret(m.password),
            tls: bool(m.tls, false),
            ca: str(m.ca),
            interval: int(m.interval, 15, 1),
            discovery_prefix: str(m.discovery_prefix, "homeassistant"),
          }
        : null,
      particulate: { ...p, night: formatRange(parseRange(p.night) ?? { from: "22:00", to: "08:30" }) },
    };
  },
  calibration: (v) => {
    const o = obj(v);
    return {
      ...o,
      humidity_scale: num(o.humidity_scale, 0.9, 0.5, 1.5),
      temperature_offset: num(o.temperature_offset, 0, -10, 10),
      humidity_offset: num(o.humidity_offset, 0, -20, 20),
    };
  },
  system: (v) => {
    const o = obj(v);
    return {
      ...o,
      timezone: str(o.timezone, "Europe/Moscow"),
      ntp_server: str(o.ntp_server),
      updates: { ...obj(o.updates), on: bool(obj(o.updates).on, true), from: str(obj(o.updates).from) },
      perf_overlay: bool(o.perf_overlay, false),
      new_year: bool(o.new_year, true),
    };
  },
};

/** A document with every default filled in and every value inside its limits. */
export function normalise<N extends DocName>(name: N, value: unknown): Docs[N] {
  return NORMALISE[name](value);
}

const DEFAULTS = Object.fromEntries(DOC_NAMES.map((n) => [n, normalise(n, undefined)])) as unknown as Docs;
export const defaults = <N extends DocName>(name: N): Docs[N] => DEFAULTS[name];

export interface Issue {
  /** JSON pointer, as in the server's 400. */
  path: string;
  message: string;
}

export function urlIssue(url: string): string | null {
  try {
    return ["https:", "http:"].includes(new URL(url).protocol) ? null : "Адрес начинается с https:// или http://";
  } catch {
    return "Это не похоже на адрес";
  }
}
export const FETCH_NAME = /^[A-Za-z0-9_-]+$/;
export const HEADER_NAME = /^[A-Za-z0-9!#$%&'*+.^_`|~-]+$/;
export const REPO = /^[A-Za-z0-9-]+\/[A-Za-z0-9._-]+$/;
export const UPDATE_FROM = /^[A-Za-z0-9-]+\/[A-Za-z0-9._-]+ \S+$/;

const VALIDATE: { [N in DocName]?: (v: Docs[N]) => (Issue | false)[] } = {
  ventilation: (v) => [
    v.rearm >= v.limit && { path: "/rearm", message: "Порог повтора должен быть ниже порога тревоги" },
    v.rearm < 400 && { path: "/rearm", message: "Ниже 400 ppm CO₂ не бывает даже на улице" },
  ],
  market: (v) => [
    new Set(v.coins.map((c) => c.symbol)).size !== v.coins.length && { path: "/coins", message: "Монеты повторяются" },
    new Set(v.currencies.map((c) => c.code)).size !== v.currencies.length && {
      path: "/currencies",
      message: "Валюты повторяются",
    },
  ],
  fetch: (v) =>
    Object.entries(v).flatMap(([name, r]) => [
      !FETCH_NAME.test(name) && { path: `/${name}`, message: `Имя «${name}»: только латиница, цифры, - и _` },
      urlIssue(r.url) !== null && { path: `/${name}/url`, message: `${name}: ${urlIssue(r.url)}` },
    ]),
  config: (v) => [
    !v.device.name.trim() && { path: "/device/name", message: "У устройства должно быть имя" },
    v.mqtt !== null && !v.mqtt.host.trim() && { path: "/mqtt/host", message: "Укажите адрес брокера MQTT" },
  ],
  system: (v) => [
    v.updates.from !== "" &&
      !UPDATE_FROM.test(v.updates.from) && { path: "/updates/from", message: "Источник обновлений: OWNER/REPO ТЕГ" },
  ],
};

export function validate<N extends DocName>(name: N, value: Docs[N]): Issue[] {
  const check = VALIDATE[name] as ((v: Docs[N]) => (Issue | false)[]) | undefined;
  return (check?.(value) ?? []).filter((x): x is Issue => x !== false);
}
