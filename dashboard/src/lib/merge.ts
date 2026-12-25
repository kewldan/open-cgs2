export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

export function isObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

export function equal(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((x, i) => equal(x, b[i]));
  if (isObject(a) && isObject(b)) {
    const keys = Object.keys(a);
    return keys.length === Object.keys(b).length && keys.every((k) => k in b && equal(a[k], b[k]));
  }
  return false;
}

/** Alarms are merged one by one; any other list is a single value. */
function byAlarm(list: unknown): Map<number, Record<string, unknown>> | null {
  if (!Array.isArray(list)) return null;
  const map = new Map<number, Record<string, unknown>>();
  for (const item of list) {
    if (!isObject(item) || typeof item.alarmId !== "number") return null;
    map.set(item.alarmId, item);
  }
  return map;
}

/**
 * Three-way merge: what I changed since `base` stays mine, everything else follows `theirs`.
 * `undefined` stands for a missing key, so deletions merge as changes do.
 */
export function merge3(base: unknown, mine: unknown, theirs: unknown): unknown {
  if (equal(mine, base)) return theirs;
  if (equal(theirs, base) || equal(mine, theirs)) return mine;
  if (isObject(base) && isObject(mine) && isObject(theirs)) {
    // A secret is one value however it is written.
    if ("$secret" in mine || "$secret" in theirs) return mine;
    const out: Record<string, unknown> = {};
    for (const key of new Set([...Object.keys(theirs), ...Object.keys(mine)])) {
      const v = merge3(base[key], mine[key], theirs[key]);
      if (v !== undefined) out[key] = v;
    }
    return out;
  }
  const [b, m, t] = [byAlarm(base), byAlarm(mine), byAlarm(theirs)];
  if (b && m && t && (b.size || m.size || t.size)) {
    const out: unknown[] = [];
    for (const id of new Set([...t.keys(), ...m.keys()])) {
      const v = merge3(b.get(id), m.get(id), t.get(id));
      if (v !== undefined) out.push(v);
    }
    return out;
  }
  return mine;
}
