export type Metric = "co2" | "temperature" | "humidity" | "pm25" | "pm10" | "tvoc" | "noise" | "illuminance";
export type Level = "good" | "fair" | "poor" | "bad" | "cold" | "none";

export interface Zone {
  /** Upper bound; the last zone has none. */
  to: number;
  level: Level;
  name: string;
}

export interface MetricInfo {
  key: Metric;
  name: string;
  short: string;
  unit: string;
  digits: number;
  /** Worst first when rising; empty: no levels. */
  zones: Zone[];
  about: string;
}

const four = (a: number, b: number, c: number, names: [string, string, string, string]): Zone[] => [
  { to: a, level: "good", name: names[0] },
  { to: b, level: "fair", name: names[1] },
  { to: c, level: "poor", name: names[2] },
  { to: Infinity, level: "bad", name: names[3] },
];

// The bounds of CO2, eTVOC, PM2.5 and PM10 are the device's own (ui/qml/kit/Theme.qml).
export const METRICS: Record<Metric, MetricInfo> = {
  co2: {
    key: "co2",
    name: "Углекислый газ",
    short: "CO₂",
    unit: "ppm",
    digits: 0,
    zones: four(800, 1000, 1500, ["Свежо", "Терпимо", "Душно", "Очень душно"]),
    about: "Главный признак того, что пора проветрить.",
  },
  temperature: {
    key: "temperature",
    name: "Температура",
    short: "Темп.",
    unit: "°C",
    digits: 1,
    zones: [
      { to: 18, level: "cold", name: "Прохладно" },
      { to: 25, level: "good", name: "Комфортно" },
      { to: 28, level: "fair", name: "Тепло" },
      { to: Infinity, level: "poor", name: "Жарко" },
    ],
    about: "С учётом поправки на нагрев корпуса.",
  },
  humidity: {
    key: "humidity",
    name: "Влажность",
    short: "Влажн.",
    unit: "%",
    digits: 0,
    zones: [
      { to: 30, level: "poor", name: "Сухо" },
      { to: 40, level: "fair", name: "Суховато" },
      { to: 60, level: "good", name: "Комфортно" },
      { to: 70, level: "fair", name: "Влажновато" },
      { to: Infinity, level: "poor", name: "Сыро" },
    ],
    about: "Комфортно от 40 до 60 %.",
  },
  pm25: {
    key: "pm25",
    name: "Частицы PM2.5",
    short: "PM2.5",
    unit: "мкг/м³",
    digits: 0,
    zones: four(9, 35.4, 55.4, ["Чисто", "Средне", "Грязно", "Опасно"]),
    about: "Мелкая пыль и дым.",
  },
  pm10: {
    key: "pm10",
    name: "Частицы PM10",
    short: "PM10",
    unit: "мкг/м³",
    digits: 0,
    zones: four(54, 154, 254, ["Чисто", "Средне", "Грязно", "Опасно"]),
    about: "Крупная пыль, пыльца.",
  },
  tvoc: {
    key: "tvoc",
    name: "Летучие вещества",
    short: "eTVOC",
    unit: "",
    digits: 0,
    zones: four(66, 92, 137, ["Чисто", "Заметно", "Много", "Очень много"]),
    about: "Индекс: запахи, спирт, бытовая химия.",
  },
  noise: {
    key: "noise",
    name: "Шум",
    short: "Шум",
    unit: "дБ",
    digits: 0,
    zones: four(45, 60, 75, ["Тихо", "Разговор", "Громко", "Очень громко"]),
    about: "Средняя громкость в комнате.",
  },
  illuminance: {
    key: "illuminance",
    name: "Освещённость",
    short: "Свет",
    unit: "лк",
    digits: 0,
    zones: [],
    about: "По ней экран подбирает яркость.",
  },
};

export const METRIC_ORDER: Metric[] = [
  "co2",
  "temperature",
  "humidity",
  "pm25",
  "pm10",
  "tvoc",
  "noise",
  "illuminance",
];

export function zoneOf(metric: Metric, value: number | null | undefined): Zone | null {
  if (value === null || value === undefined) return null;
  return METRICS[metric].zones.find((z) => value <= z.to) ?? null;
}

export const levelColor = (level: Level) => `var(--${level === "none" ? "ice" : level})`;

const RANK: Level[] = ["good", "fair", "poor", "bad"];

/** The room's air as a whole: the worst of what is breathed. */
export function airLevel(s: Partial<Record<Metric, number | null>> | undefined): {
  level: Level;
  cause: Metric | null;
} {
  let level: Level = "none";
  let cause: Metric | null = null;
  for (const metric of ["co2", "pm25", "pm10", "tvoc"] as const) {
    const zone = zoneOf(metric, s?.[metric]);
    if (zone && (level === "none" || RANK.indexOf(zone.level) > RANK.indexOf(level))) {
      level = zone.level;
      cause = metric;
    }
  }
  return { level, cause };
}

export function airPhrase(level: Level, cause: Metric | null): { title: string; hint: string } {
  if (level === "none") return { title: "Ждём показаний", hint: "Датчики ещё не прислали данные." };
  if (level === "good") return { title: "Воздух свежий", hint: "Все показатели в норме." };
  const what = cause ? METRICS[cause].short : "";
  if (cause === "co2")
    return level === "fair"
      ? { title: "Становится душно", hint: "CO₂ подбирается к тысяче ppm." }
      : { title: "Пора проветрить", hint: level === "bad" ? "CO₂ выше 1500 ppm." : "CO₂ выше 1000 ppm." };
  if (cause === "tvoc")
    return {
      title: level === "fair" ? "Есть запахи" : "Много летучих веществ",
      hint: "Помогут вытяжка или открытое окно.",
    };
  return level === "fair"
    ? { title: "Воздух средний", hint: `${what} немного выше нормы.` }
    : { title: "Много пыли", hint: `${what} выше нормы, лучше закрыть окна.` };
}
