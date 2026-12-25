import { describe, expect, it } from "bun:test";

import { type Alarm, defaults, normalise } from "@/lib/docs";
import { merge3 } from "@/lib/merge";
import * as sync from "@/lib/sync";

const wire = (rev: number, value: unknown, synced = true) => ({ rev, synced, error: null, value });
const alarm = (alarmId: number, hour = 7): Alarm => normalise("alarms", [{ alarmId, hour }])[0]!;

describe("merge3", () => {
  it("keeps mine and takes the rest of theirs", () => {
    expect(
      merge3({ a: 1, b: 1, c: { d: 1, e: 1 } }, { a: 2, b: 1, c: { d: 1, e: 2 } }, { a: 1, b: 3, c: { d: 4, e: 1 } }),
    ).toEqual({ a: 2, b: 3, c: { d: 4, e: 2 } });
  });
  it("merges deletions both ways", () => {
    expect(merge3({ a: 1, b: 1 }, { b: 1 }, { a: 1, b: 2 })).toEqual({ b: 2 });
    expect(merge3({ a: 1, b: 1 }, { a: 5, b: 1 }, { a: 1 })).toEqual({ a: 5 });
  });
  it("merges alarms one by one", () => {
    const [a, b, c] = [alarm(1), alarm(2), alarm(3)];
    expect(merge3([a, b], [{ ...a, hour: 9 }, b], [a, b, c])).toEqual([{ ...a, hour: 9 }, b, c]);
    expect(merge3([a, b], [b], [a, { ...b, hour: 5 }])).toEqual([{ ...b, hour: 5 }]);
  });
  it("treats other lists and secrets as one value", () => {
    expect(merge3([1], [2, 3], [4])).toEqual([2, 3]);
    expect(merge3({ $secret: "/a" }, { $secret: "/b" }, { $secret: "/c" })).toEqual({ $secret: "/b" });
  });
});

describe("a document's slot", () => {
  const start = sync.receive("sound", { doc: null, draft: null }, wire(1, { alarm: 50 }));

  it("fills in the defaults", () => expect(start.doc?.value).toEqual({ ...defaults("sound"), alarm: 50 }));

  it("does not clobber an edited field with an incoming document", () => {
    let s = sync.edit("sound", start, { ...start.doc!.value, alarm: 70 });
    s = sync.receive("sound", s, wire(2, { alarm: 10, alert: 5 }));
    expect(sync.slotValue("sound", s)).toMatchObject({ alarm: 70, alert: 5 });
    expect(sync.syncState(s, true)).toBe("saving");
  });

  it("drops a draft that comes back to what is stored", () => {
    const s = sync.edit("sound", start, { ...start.doc!.value, alarm: 70 });
    expect(sync.edit("sound", s, start.doc!.value).draft).toBeNull();
  });

  it("goes from saving to waiting or applying to applied", () => {
    let s = sync.edit("sound", start, { ...start.doc!.value, alarm: 70 });
    const sent = s.draft!.value;
    s = sync.stored("sound", sync.sending(s), sent, 2);
    expect(s).toMatchObject({ doc: { rev: 2, synced: false, value: { alarm: 70 } }, draft: null });
    expect(sync.syncState(s, false)).toBe("waiting");
    expect(sync.syncState(s, true)).toBe("applying");
    s = sync.receive("sound", s, wire(2, sent));
    expect(sync.syncState(s, true)).toBe("applied");
  });

  it("keeps what was edited while the save was on its way", () => {
    let s = sync.sending(sync.edit("sound", start, { ...start.doc!.value, alarm: 70 }));
    const sent = s.draft!.value;
    s = sync.edit("sound", s, { ...sent, alert: 1 });
    s = sync.receive("sound", s, wire(2, sent, false)); // Our own echo.
    s = sync.stored("sound", s, sent, 2);
    expect(s.draft).toMatchObject({ sending: false, value: { alarm: 70, alert: 1 } });
  });

  it("keeps a change taken back while it was being saved", () => {
    let s = sync.sending(sync.edit("sound", start, { ...start.doc!.value, alarm: 70 }));
    const sent = s.draft!.value;
    s = sync.edit("sound", s, start.doc!.value);
    s = sync.stored("sound", s, sent, 2);
    expect(s.draft?.value.alarm).toBe(50);
  });

  it("shows the server's and the device's errors", () => {
    const s = sync.edit("sound", start, { ...start.doc!.value, alarm: 70 });
    expect(sync.syncState(sync.failed(s, "bad"), true)).toBe("error");
    expect(
      sync.syncState(sync.receive("sound", start, { ...wire(3, {}), synced: false, error: "disk full" }), true),
    ).toBe("error");
  });

  it("undoes one change and leaves later ones", () => {
    const before = [alarm(1), alarm(2)];
    const after = [alarm(2)];
    expect(
      sync
        .undo("alarms", before, after, [{ ...alarm(2), hour: 9, displayTime: "09:00" }, alarm(3)])
        .map((a) => [a.alarmId, a.hour])
        .sort((a, b) => a[0]! - b[0]!),
    ).toEqual([
      [1, 7],
      [2, 9],
      [3, 7],
    ]);
  });
});
