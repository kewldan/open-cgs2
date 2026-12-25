const plurals = new Intl.PluralRules("ru");

export function plural(n: number, one: string, few: string, many: string): string {
  const rule = plurals.select(n);
  return rule === "one" ? one : rule === "few" ? few : many;
}

export const count = (n: number, one: string, few: string, many: string) => `${n} ${plural(n, one, few, many)}`;

export function num(v: number | null | undefined, digits = 0): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return "—";
  return v.toLocaleString("ru-RU", {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
    useGrouping: Math.abs(v) >= 10000,
  });
}

/** "2 д 4 ч", "3 ч 12 мин", "5 мин". */
export function duration(minutes: number): string {
  const m = Math.max(0, Math.round(minutes));
  const [d, h, r] = [Math.floor(m / 1440), Math.floor((m % 1440) / 60), m % 60];
  if (d) return h ? `${d} д ${h} ч` : `${d} д`;
  if (h) return r ? `${h} ч ${r} мин` : `${h} ч`;
  return `${r} мин`;
}

export function ago(ms: number, now: number): string {
  const s = Math.max(0, (now - ms) / 1000);
  if (s < 45) return "только что";
  if (s < 86400 * 2) return `${duration(Math.max(1, s / 60))} назад`;
  return new Date(ms).toLocaleDateString("ru-RU", { day: "numeric", month: "long" });
}

export function bytes(n: number): string {
  if (n >= 1024 ** 3) return `${num(n / 1024 ** 3, 1)} ГБ`;
  return `${num(n / 1024 ** 2)} МБ`;
}

export const WEEKDAYS = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
export const WEEKDAYS_FULL = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];

export function repeatText(days: number[]): string {
  const s = [...days].sort((a, b) => a - b).join("");
  if (!s) return "Один раз";
  if (s === "1234567") return "Каждый день";
  if (s === "12345") return "По будням";
  if (s === "67") return "По выходным";
  return s
    .split("")
    .map((d) => WEEKDAYS[Number(d) - 1])
    .join(", ");
}
