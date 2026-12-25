export interface Range {
  from: string;
  to: string;
}

export const DAY = 1440;
const pad = (n: number) => String(n).padStart(2, "0");

/** "07:30" as minutes after midnight, or null. */
export function parseTime(s: unknown): number | null {
  const m = typeof s === "string" ? /^(\d{1,2}):(\d{2})$/.exec(s.trim()) : null;
  if (!m) return null;
  const [h, min] = [Number(m[1]), Number(m[2])];
  return h < 24 && min < 60 ? h * 60 + min : null;
}

export function formatTime(minutes: number): string {
  const m = ((Math.round(minutes) % DAY) + DAY) % DAY;
  return `${pad(Math.floor(m / 60))}:${pad(m % 60)}`;
}

/** Length of a range in minutes, across midnight if need be; equal ends are an empty range. */
export function rangeLength(r: Range): number {
  return ((parseTime(r.to) ?? 0) - (parseTime(r.from) ?? 0) + DAY) % DAY;
}

/** Whether the minute is in [from, to). */
export function inRange(r: Range, minute: number): boolean {
  return (minute - (parseTime(r.from) ?? 0) + DAY) % DAY < rangeLength(r);
}

export function parseRange(s: unknown): Range | null {
  if (typeof s !== "string") return null;
  const [from, to, rest] = s.split("-");
  const [a, b] = [parseTime(from), parseTime(to)];
  return rest === undefined && a !== null && b !== null ? { from: formatTime(a), to: formatTime(b) } : null;
}

export const formatRange = (r: Range) => `${r.from}-${r.to}`;

export interface Wall {
  year: number;
  month: number;
  day: number;
  /** 1 Monday – 7 Sunday. */
  weekday: number;
  hour: number;
  minute: number;
  second: number;
}

const formats = new Map<string, Intl.DateTimeFormat>();

/** The wall clock in a time zone; an unknown zone falls back to the browser's. */
export function wallClock(ms: number, timeZone?: string): Wall {
  const key = timeZone ?? "";
  let f = formats.get(key);
  if (!f) {
    const options: Intl.DateTimeFormatOptions = {
      hourCycle: "h23",
      year: "numeric",
      month: "numeric",
      day: "numeric",
      hour: "numeric",
      minute: "numeric",
      second: "numeric",
    };
    try {
      f = new Intl.DateTimeFormat("en-US", { ...options, timeZone: timeZone || undefined });
    } catch {
      f = new Intl.DateTimeFormat("en-US", options);
    }
    formats.set(key, f);
  }
  const p = Object.fromEntries(f.formatToParts(ms).map((x) => [x.type, Number(x.value)]));
  const [year, month, day] = [p.year ?? 1970, p.month ?? 1, p.day ?? 1];
  const weekday = new Date(Date.UTC(year, month - 1, day)).getUTCDay() || 7;
  return { year, month, day, weekday, hour: p.hour ?? 0, minute: p.minute ?? 0, second: p.second ?? 0 };
}

/** Minutes until an alarm next rings, seen from `now`; one for this very minute rings in a day or a week. */
export function minutesUntil(alarm: { hour: number; minute: number; repeatDays: number[] }, now: Wall): number {
  const delta = alarm.hour * 60 + alarm.minute - (now.hour * 60 + now.minute);
  if (alarm.repeatDays.length === 0) return delta > 0 ? delta : delta + DAY;
  let best = Infinity;
  for (const day of alarm.repeatDays) {
    let m = ((day - now.weekday + 7) % 7) * DAY + delta;
    if (m <= 0) m += 7 * DAY;
    best = Math.min(best, m);
  }
  return best;
}
