import { describe, expect, it } from "bun:test";

import { airLevel, zoneOf } from "@/lib/air";
import { normalise, PAGE_IDS, validate } from "@/lib/docs";
import { count, duration, repeatText } from "@/lib/format";
import { niceTicks, series, stats } from "@/lib/history";
import { formatCode, validCode } from "@/lib/matter";
import { formatTime, inRange, minutesUntil, parseRange, parseTime, rangeLength, wallClock } from "@/lib/time";

describe("time ranges", () => {
  it("parses and formats", () => {
    expect([parseTime("07:30"), parseTime("24:00"), parseTime("7"), parseTime(null)]).toEqual([450, null, null, null]);
    expect([formatTime(450), formatTime(1440), formatTime(-10)]).toEqual(["07:30", "00:00", "23:50"]);
    expect(parseRange("22:00-08:30")).toEqual({ from: "22:00", to: "08:30" });
    expect(parseRange("22:00")).toBeNull();
  });
  it("crosses midnight", () => {
    const night = { from: "22:00", to: "08:30" };
    expect(rangeLength(night)).toBe(630);
    expect([1320, 0, 509, 510, 1319].map((m) => inRange(night, m))).toEqual([true, true, true, false, false]);
    expect(inRange({ from: "08:00", to: "08:00" }, 480)).toBe(false);
  });
  it("counts to the next alarm", () => {
    const now = wallClock(Date.UTC(2026, 0, 2, 4, 0), "Europe/Moscow"); // Friday, 07:00.
    expect(now).toMatchObject({ weekday: 5, hour: 7, minute: 0 });
    const at = (hour: number, repeatDays: number[]) => minutesUntil({ hour, minute: 0, repeatDays }, now);
    expect(at(8, [])).toBe(60);
    expect(at(6, [])).toBe(23 * 60);
    expect(at(7, [5])).toBe(7 * 1440);
    expect(at(6, [1, 2, 3, 4, 5])).toBe(3 * 1440 - 60);
  });
  it("survives an unknown zone", () => expect(wallClock(0, "Mars/Base").year).toBeGreaterThan(1968));
});

describe("documents", () => {
  it("fills in, clamps and keeps unknown keys", () => {
    expect(normalise("screen", { level: 5000, idle: 7, future: 1 })).toMatchObject({
      level: 1000,
      idle: 5,
      auto: true,
      future: 1,
      night: { from: "00:00" },
    });
  });
  it("keeps the pages' order and adds missing ones", () => {
    const { pages } = normalise("ui", { pages: [{ id: "plug", on: false }, { id: "nope" }, { id: "plug" }] });
    expect(pages[0]).toEqual({ id: "plug", on: false });
    expect(pages.map((p) => p.id).sort()).toEqual([...PAGE_IDS].sort());
  });
  it("gives alarms unique ids", () => {
    expect(normalise("alarms", [{ alarmId: 2 }, { alarmId: 2 }, {}]).map((a) => a.alarmId)).toEqual([2, 3, 4]);
  });
  it("reads a plain number in the portfolio", () =>
    expect(normalise("portfolio", { BTC: 0.05 })).toEqual({ BTC: { amount: 0.05 } }));
  it("validates", () => {
    const v = normalise("ventilation", { limit: 900, rearm: 950 });
    expect(validate("ventilation", v)[0]?.path).toBe("/rearm");
    expect(validate("fetch", normalise("fetch", { "a b": { url: "ftp://x" } }))).toHaveLength(2);
    expect(validate("sound", normalise("sound", {}))).toEqual([]);
  });
});

describe("air", () => {
  it("levels", () => {
    expect([zoneOf("co2", 800)?.level, zoneOf("co2", 801)?.level, zoneOf("co2", null)]).toEqual(["good", "fair", null]);
    expect(airLevel({ co2: 700, pm25: 60 })).toEqual({ level: "bad", cause: "pm25" });
    expect(airLevel({})).toEqual({ level: "none", cause: null });
  });
});

describe("history", () => {
  const h = {
    step: 60,
    columns: ["time", "co2"],
    rows: [
      [0, 500],
      [60, 700],
      [120, null],
      [180, null],
      [240, null],
      [300, 900],
    ],
  };
  it("leaves gaps", () => expect(series(h, "co2", 100).map((p) => p?.v ?? null)).toEqual([500, 700, null, 900]));
  it("gathers with the spread", () => {
    const p = series(h, "co2", 3);
    expect(p[0]).toMatchObject({ v: 600, min: 500, max: 700 });
    expect(stats(p)).toMatchObject({ min: 500, max: 900 });
  });
  it("picks round ticks", () => expect(niceTicks(480, 1210)).toEqual([400, 600, 800, 1000, 1200, 1400]));
});

describe("words", () => {
  it("counts in Russian", () =>
    expect([1, 3, 11, 22].map((n) => count(n, "день", "дня", "дней"))).toEqual([
      "1 день",
      "3 дня",
      "11 дней",
      "22 дня",
    ]));
  it("durations and days", () => {
    expect([duration(5), duration(125), duration(1500)]).toEqual(["5 мин", "2 ч 5 мин", "1 д 1 ч"]);
    expect([repeatText([]), repeatText([5, 1, 2, 3, 4]), repeatText([7, 1])]).toEqual([
      "Один раз",
      "По будням",
      "Пн, Вс",
    ]);
  });
  it("checks a Matter code", () => {
    expect([validCode("3497-011-2332"), validCode("3497-011-2333"), validCode("123")]).toEqual([true, false, false]);
    expect(formatCode("34970112332")).toBe("3497-011-2332");
  });
});
