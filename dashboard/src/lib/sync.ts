// What happens to one document between the form, the server and the device. Pure, so that it can be tested.
import { type DocName, type Docs, normalise } from "./docs";
import { equal, merge3 } from "./merge";
import { redact, repoint } from "./secrets";

export interface Doc<N extends DocName = DocName> {
  rev: number;
  /** The device has applied this revision. */
  synced: boolean;
  /** Why the device refused it. */
  error: string | null;
  value: Docs[N];
}

/** Edits the server does not have yet. */
export interface Draft<N extends DocName = DocName> {
  /** What the edits were made on. */
  base: Docs[N];
  value: Docs[N];
  sending: boolean;
  error: string | null;
}

export interface Slot<N extends DocName = DocName> {
  doc: Doc<N> | null;
  draft: Draft<N> | null;
}

export type SyncState = "applied" | "saving" | "waiting" | "applying" | "error";

export const EMPTY: Slot = { doc: null, draft: null };

export function slotValue<N extends DocName>(name: N, slot: Slot<N> | undefined): Docs[N] | null {
  return slot?.draft?.value ?? slot?.doc?.value ?? null;
}

/** A document from the server: fields edited here keep the edit, the rest follow it. */
export function receive<N extends DocName>(
  name: N,
  slot: Slot<N>,
  wire: { rev: number; synced: boolean; error: string | null; value: unknown },
): Slot<N> {
  const doc: Doc<N> = { rev: wire.rev, synced: wire.synced, error: wire.error, value: normalise(name, wire.value) };
  // An ack repeats the value; keeping the object keeps what is drawn from it.
  if (slot.doc && equal(slot.doc.value, doc.value)) doc.value = slot.doc.value;
  if (!slot.draft) return { doc, draft: null };
  const value = normalise(name, merge3(slot.draft.base, slot.draft.value, doc.value));
  if (!slot.draft.sending && equal(value, doc.value)) return { doc, draft: null };
  return { doc, draft: { ...slot.draft, base: doc.value, value } };
}

export function edit<N extends DocName>(name: N, slot: Slot<N>, value: Docs[N]): Slot<N> {
  const base = slot.draft?.base ?? slot.doc?.value ?? normalise(name, undefined);
  if (!slot.draft?.sending && slot.doc && equal(value, slot.doc.value)) return { doc: slot.doc, draft: null };
  return { doc: slot.doc, draft: { base, value, sending: slot.draft?.sending ?? false, error: null } };
}

export function sending<N extends DocName>(slot: Slot<N>): Slot<N> {
  return slot.draft ? { doc: slot.doc, draft: { ...slot.draft, sending: true, error: null } } : slot;
}

/** `sent` was stored as `rev`; what was edited meanwhile stays a draft. */
export function stored<N extends DocName>(name: N, slot: Slot<N>, sent: Docs[N], rev: number): Slot<N> {
  const doc: Doc<N> =
    slot.doc && slot.doc.rev >= rev
      ? slot.doc
      : { rev, synced: false, error: null, value: normalise(name, redact(name, sent)) };
  if (!slot.draft) return { doc, draft: null };
  // Both sides first name their secrets by where they are stored now.
  const merged = normalise(name, merge3(repoint(name, sent, sent), repoint(name, sent, slot.draft.value), doc.value));
  return equal(merged, doc.value)
    ? { doc, draft: null }
    : { doc, draft: { base: doc.value, value: merged, sending: false, error: null } };
}

export function failed<N extends DocName>(slot: Slot<N>, error: string | null): Slot<N> {
  return slot.draft ? { doc: slot.doc, draft: { ...slot.draft, sending: false, error } } : slot;
}

export function syncState(slot: Slot | undefined, online: boolean): SyncState {
  if (slot?.draft) return slot.draft.error ? "error" : "saving";
  if (!slot?.doc || (slot.doc.synced && !slot.doc.error)) return "applied";
  if (slot.doc.error) return "error";
  return online ? "applying" : "waiting";
}

/** Takes one change back out of a document that may have moved on since. */
export function undo<N extends DocName>(name: N, before: Docs[N], after: Docs[N], current: Docs[N]): Docs[N] {
  return normalise(name, merge3(after, before, current));
}
