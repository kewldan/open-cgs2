"use client";

import { toast } from "sonner";
import { create } from "zustand";

import { ApiError, BASE, call, type Calls, type Op, type PanelEvent, request, setUnauthorizedHandler } from "./api";
import { defaults, DOC_NAMES, DOC_TITLES, type DocName, type Docs, validate } from "./docs";
import type { DeviceState, Sensors } from "./state";
import * as sync from "./sync";

export type Slots = { [N in DocName]?: sync.Slot<N> };
export type Link = "connecting" | "open" | "lost";

interface Store {
  link: Link;
  /** The first snapshot is here. */
  ready: boolean;
  signedOut: boolean;
  device: { online: boolean; seen: number | null };
  slots: Slots;
  state: DeviceState;
  /** Readings since the dashboard was opened. */
  live: { at: number; sensors: Partial<Sensors>; watts: number | null }[];
  events: PanelEvent[];
  /** A message sent from here, while the device shows it. */
  message: { text: string; until: number } | null;
  sound: string | null;
}

export const useStore = create<Store>(() => ({
  link: "connecting",
  ready: false,
  signedOut: false,
  device: { online: false, seen: null },
  slots: {},
  state: {},
  live: [],
  events: [],
  message: null,
  sound: null,
}));
const { getState: get, setState: set } = useStore;

const LIVE = 180;

function slotOf<N extends DocName>(name: N): sync.Slot<N> {
  return (get().slots[name] ?? sync.EMPTY) as sync.Slot<N>;
}
function putSlot<N extends DocName>(name: N, slot: sync.Slot<N>) {
  set((s) => ({ slots: { ...s.slots, [name]: slot } }));
}

// ---- Documents ----

const SAVE_AFTER = 500;
const timers = new Map<DocName, { at: number; id: ReturnType<typeof setTimeout> }>();
const retries = new Map<DocName, number>();

function schedule(name: DocName, delay: number, keepLater = true) {
  const old = timers.get(name);
  const at = Date.now() + delay;
  // A deletion waits out its undo; an edit meanwhile does not send it sooner.
  if (old && keepLater && old.at > at) return;
  if (old) clearTimeout(old.id);
  timers.set(name, { at, id: setTimeout(() => void save(name), delay) });
}
function unschedule(name: DocName) {
  const t = timers.get(name);
  if (t) clearTimeout(t.id);
  timers.delete(name);
}

async function save(name: DocName, keepalive = false): Promise<void> {
  unschedule(name);
  const { draft } = slotOf(name);
  if (!draft || draft.sending) return;
  const sent = draft.value;
  const issue = validate(name, sent as never)[0];
  if (issue) {
    putSlot(name, sync.failed(slotOf(name), issue.message));
    return;
  }
  putSlot(name, sync.sending(slotOf(name)));
  try {
    const { rev } = await request<{ rev: number }>("PUT", `/docs/${name}`, { value: sent }, { keepalive });
    retries.delete(name);
    putSlot(name, sync.stored(name, slotOf(name), sent as never, rev));
    if (slotOf(name).draft) schedule(name, SAVE_AFTER);
  } catch (e) {
    const status = e instanceof ApiError ? e.status : 0;
    if (status === 0 || status >= 500 || status === 429) {
      const n = (retries.get(name) ?? 0) + 1;
      retries.set(name, n);
      putSlot(name, sync.failed(slotOf(name), null));
      schedule(name, Math.min(30_000, 1500 * 2 ** n));
    } else {
      const { message, path } = e as ApiError;
      putSlot(name, sync.failed(slotOf(name), path ? `${message} (${path})` : message));
      toast.error(`${DOC_TITLES[name]}: не сохранилось`, { description: message });
    }
  }
}

function flush() {
  for (const name of DOC_NAMES) if (slotOf(name).draft && !slotOf(name).draft?.error) void save(name, true);
}

export function docValue<N extends DocName>(name: N): Docs[N] {
  return sync.slotValue(name, slotOf(name)) ?? defaults(name);
}

export function editDoc<N extends DocName>(
  name: N,
  change: (value: Docs[N]) => Docs[N],
  options: { hold?: number } = {},
) {
  const slot = sync.edit(name, slotOf(name), change(docValue(name)));
  putSlot(name, slot);
  if (slot.draft) schedule(name, options.hold ?? SAVE_AFTER);
  else unschedule(name);
}

const UNDO_FOR = 6000;

/** A change worth regretting: a toast offers to take it back. With `hold` it is not sent until then, as a deleted secret cannot be restored. */
export function editWithUndo<N extends DocName>(
  name: N,
  text: string,
  change: (value: Docs[N]) => Docs[N],
  hold = false,
) {
  const before = docValue(name);
  editDoc(name, change, hold ? { hold: UNDO_FOR + 500 } : {});
  const after = docValue(name);
  toast(text, {
    duration: UNDO_FOR,
    action: {
      label: "Вернуть",
      onClick: () => {
        editDoc(name, (v) => sync.undo(name, before, after, v));
        if (slotOf(name).draft) schedule(name, SAVE_AFTER, false);
      },
    },
  });
}

/** Sends a document again after an error. */
export async function resend(name: DocName) {
  if (slotOf(name).draft) return save(name);
  try {
    const { rev } = await request<{ rev: number }>("PUT", `/docs/${name}`, { value: docValue(name) });
    putSlot(name, sync.stored(name, slotOf(name), docValue(name) as never, rev));
  } catch (e) {
    toast.error(e instanceof Error ? e.message : "Не получилось");
  }
}

/** Drops the edits the server refused. */
export function discard(name: DocName) {
  unschedule(name);
  putSlot(name, { ...slotOf(name), draft: null });
}

// ---- Operations ----

export const OFFLINE = "Устройство не в сети. Настройки сохранятся и применятся позже, а команды сейчас не дойдут.";

/** Runs an operation and says what went wrong; resolves to whether it worked. */
export async function run<O extends Op>(op: O, args: Calls[O], ok?: string): Promise<boolean> {
  if (!get().device.online) {
    toast.warning("Устройство не в сети", { description: OFFLINE.split(". ")[1] });
    return false;
  }
  // The switches answer at once; the device's state follows and has the last word.
  const undoState = get().state;
  if (op === "screen")
    set((s) => ({ state: { ...s.state, screen: { level: 500, ...s.state.screen, ...(args as Calls["screen"]) } } }));
  if (op === "plug" && undoState.plug)
    set((s) => ({ state: { ...s.state, plug: { ...s.state.plug!, ...(args as Calls["plug"]) } } }));
  try {
    await call(op, args);
    if (op === "message") {
      const { text, seconds } = args as Calls["message"];
      set({ message: { text, until: Date.now() + seconds * 1000 } });
    }
    if (ok) toast.success(ok);
    return true;
  } catch (e) {
    if (op === "screen") set((s) => ({ state: { ...s.state, screen: undoState.screen } }));
    if (op === "plug") set((s) => ({ state: { ...s.state, plug: undoState.plug } }));
    toast.error("Не получилось", { description: e instanceof Error ? e.message : undefined });
    return false;
  }
}

let soundTimer: ReturnType<typeof setTimeout> | undefined;
/** Plays a sound on the device, or stops the one already playing under this id. */
export async function toggleSound(id: string, args: Calls["test_sound"]) {
  clearTimeout(soundTimer);
  if (get().sound === id) {
    set({ sound: null });
    await run("stop_sound", {});
    return;
  }
  set({ sound: id });
  if (!(await run("test_sound", args))) set({ sound: null });
  else soundTimer = setTimeout(() => set((s) => (s.sound === id ? { sound: null } : s)), 12_000);
}

// ---- The connection ----

type Wire =
  | {
      type: "snapshot";
      device: Store["device"];
      docs: Record<string, { rev: number; synced: boolean; error: string | null; value: unknown }>;
      state: DeviceState;
    }
  | { type: "device"; device: Store["device"] }
  | { type: "doc"; name: string; doc: { rev: number; synced: boolean; error: string | null; value: unknown } }
  | { type: "state"; state: DeviceState }
  | { type: "event"; event: PanelEvent };

const known = (name: string): name is DocName => (DOC_NAMES as string[]).includes(name);

function receiveState(old: DeviceState, news: DeviceState): Partial<Store> {
  const state = { ...old, ...news };
  if (!news.sensors && !news.plug) return { state };
  const point = { at: Date.now(), sensors: state.sensors ?? {}, watts: state.plug?.watts ?? null };
  return { state, live: [...get().live, point].slice(-LIVE) };
}

function onMessage(m: Wire) {
  switch (m.type) {
    case "snapshot": {
      const slots = { ...get().slots };
      for (const [name, doc] of Object.entries(m.docs))
        if (known(name)) slots[name] = sync.receive(name, slotOf(name), doc) as never;
      set({ ready: true, link: "open", device: m.device, slots, ...receiveState({}, m.state) });
      for (const name of DOC_NAMES)
        if (slotOf(name).draft && !slotOf(name).draft?.error && !timers.has(name)) schedule(name, 100);
      break;
    }
    case "device":
      set({ device: m.device });
      break;
    case "doc":
      if (known(m.name)) {
        const before = slotOf(m.name).doc;
        putSlot(m.name, sync.receive(m.name, slotOf(m.name), m.doc) as never);
        if (m.doc.error && m.doc.error !== before?.error)
          toast.error(`${DOC_TITLES[m.name]}: устройство отказалось`, { description: m.doc.error });
      }
      break;
    case "state":
      set(receiveState(get().state, m.state));
      break;
    case "event":
      set((s) => ({ events: [m.event, ...s.events].slice(0, 100) }));
      break;
  }
}

let socket: WebSocket | null = null;
let attempt = 0;
let reconnect: ReturnType<typeof setTimeout> | undefined;
let hiddenTimer: ReturnType<typeof setTimeout> | undefined;
let running = false;

function open() {
  clearTimeout(reconnect);
  if (!running || socket) return;
  const url = new URL(`${BASE}/api/ws`, location.href);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  const ws = new WebSocket(url);
  socket = ws;
  ws.onmessage = (e) => {
    attempt = 0;
    try {
      onMessage(JSON.parse(String(e.data)) as Wire);
    } catch (err) {
      console.error("Unreadable message", err);
    }
  };
  ws.onclose = () => {
    if (socket !== ws) return;
    socket = null;
    if (!running) return;
    set({ link: "lost" });
    attempt += 1;
    // A refused handshake looks like any other: ask whether the session is still good.
    request("GET", "/me").catch(() => {});
    if (!document.hidden)
      reconnect = setTimeout(open, Math.min(30_000, 500 * 2 ** attempt) * (0.7 + Math.random() * 0.6));
  };
}

function close() {
  const ws = socket;
  socket = null;
  ws?.close();
}

function onVisibility() {
  clearTimeout(hiddenTimer);
  if (document.hidden) {
    flush();
    // The device sends readings every 2 s while someone watches; a hidden tab does not.
    hiddenTimer = setTimeout(close, 60_000);
  } else if (!socket) {
    attempt = 0;
    open();
  }
}
function onOnline() {
  attempt = 0;
  open();
}

/** Connects for as long as the app is shown; returns the way out. */
export function start(): () => void {
  running = true;
  set({ signedOut: false });
  setUnauthorizedHandler(() => set({ signedOut: true }));
  open();
  document.addEventListener("visibilitychange", onVisibility);
  window.addEventListener("online", onOnline);
  window.addEventListener("pagehide", flush);
  return () => {
    running = false;
    clearTimeout(reconnect);
    clearTimeout(hiddenTimer);
    close();
    document.removeEventListener("visibilitychange", onVisibility);
    window.removeEventListener("online", onOnline);
    window.removeEventListener("pagehide", flush);
  };
}

/** Forgets everything of the session. */
export function reset() {
  for (const name of DOC_NAMES) unschedule(name);
  set(useStore.getInitialState(), true);
}

// ---- Hooks ----

export function useDoc<N extends DocName>(name: N): Docs[N] {
  return useStore((s) => sync.slotValue(name, s.slots[name] as sync.Slot<N> | undefined) ?? defaults(name));
}
export const useOnline = () => useStore((s) => s.link === "open" && s.device.online);
export const useSensors = () => useStore((s) => s.state.sensors);
