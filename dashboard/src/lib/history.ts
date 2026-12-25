import type { Metric } from "./air";
import type { History, HistoryRange } from "./api";

export interface Point {
  t: number;
  v: number;
  min: number;
  max: number;
}

export const RANGES: { id: HistoryRange; name: string; full: string; seconds: number }[] = [
  { id: "24h", name: "24 ч", full: "сутки", seconds: 86400 },
  { id: "7d", name: "7 дней", full: "неделю", seconds: 7 * 86400 },
  { id: "30d", name: "30 дней", full: "месяц", seconds: 30 * 86400 },
  { id: "1y", name: "Год", full: "год", seconds: 365 * 86400 },
];

/** A metric's points, gathered into at most `limit` steps with the spread inside each; null is a gap. */
export function series(h: History, metric: Metric, limit: number): (Point | null)[] {
  const col = h.columns.indexOf(metric);
  const time = h.columns.indexOf("time");
  if (col < 0 || time < 0 || h.rows.length === 0) return [];
  const first = h.rows[0]?.[time] ?? 0;
  const last = h.rows.at(-1)?.[time] ?? 0;
  const step = Math.max(h.step, h.step * Math.ceil((last - first) / h.step / limit)) || 1;
  const out: (Point | null)[] = [];
  let bucket = -1;
  let acc: { t: number; sum: number; n: number; min: number; max: number } | null = null;
  const push = () => {
    if (acc) out.push({ t: acc.t / acc.n, v: acc.sum / acc.n, min: acc.min, max: acc.max });
    acc = null;
  };
  for (const row of h.rows) {
    const [t, v] = [row[time], row[col]];
    if (t === null || t === undefined) continue;
    if (v === null || v === undefined) continue;
    const b = Math.floor((t - first) / step);
    if (b !== bucket) {
      push();
      if (bucket >= 0 && b > bucket + 1 && out.at(-1) !== null) out.push(null);
      bucket = b;
      acc = { t: 0, sum: 0, n: 0, min: v, max: v };
    }
    if (acc) {
      acc = { t: acc.t + t, sum: acc.sum + v, n: acc.n + 1, min: Math.min(acc.min, v), max: Math.max(acc.max, v) };
    }
  }
  push();
  return out;
}

export function stats(points: (Point | null)[]): { min: number; max: number; avg: number } | null {
  let [min, max, sum, n] = [Infinity, -Infinity, 0, 0];
  for (const p of points) {
    if (!p) continue;
    min = Math.min(min, p.min);
    max = Math.max(max, p.max);
    sum += p.v;
    n += 1;
  }
  return n ? { min, max, avg: sum / n } : null;
}

/** Round axis values covering [min, max]. */
export function niceTicks(min: number, max: number, n = 4): number[] {
  if (!(max > min)) return [min];
  const raw = (max - min) / n;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((x) => x * mag).find((x) => x >= raw) ?? 10 * mag;
  const out: number[] = [];
  for (let i = Math.floor(min / step); i <= Math.ceil(max / step); i++) out.push(Number((i * step).toPrecision(10)));
  return out;
}

/** The point nearest in time. */
export function nearest(points: (Point | null)[], t: number): Point | null {
  let best: Point | null = null;
  for (const p of points) if (p && (!best || Math.abs(p.t - t) < Math.abs(best.t - t))) best = p;
  return best;
}
