"use client";

import { useEffect, useState } from "react";

import { type History, type HistoryRange, request } from "./api";

interface Entry {
  at: number;
  data: History;
}
const cache = new Map<HistoryRange, Entry>();
const FRESH = 60_000;

/** The readings of a range; while a new one loads, `data` is the last one shown and `stale` says so. */
export function useHistory(range: HistoryRange) {
  const [state, setState] = useState<{ range: HistoryRange; data: History | null; error: string | null }>(() => ({
    range,
    data: cache.get(range)?.data ?? null,
    error: null,
  }));
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    const load = () => {
      const entry = cache.get(range);
      if (entry && Date.now() - entry.at < FRESH) return Promise.resolve(entry.data);
      return request<History>("GET", `/history?range=${range}`).then((data) => {
        cache.set(range, { at: Date.now(), data });
        return data;
      });
    };
    const go = () =>
      load().then(
        (data) => live && setState({ range, data, error: null }),
        (e: Error) => live && setState((s) => ({ range, data: s.range === range ? s.data : null, error: e.message })),
      );
    void go();
    const timer = setInterval(() => !document.hidden && void go(), 5 * 60_000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [range, attempt]);
  return {
    data: state.data,
    shown: state.range,
    stale: state.range !== range,
    error: state.error,
    retry: () => setAttempt((n) => n + 1),
  };
}
