"use client";

import { useSyncExternalStore } from "react";

const subscribe = (f: () => void) => {
  window.addEventListener("popstate", f);
  return () => window.removeEventListener("popstate", f);
};

/** A parameter of the address, null while the page is not live yet. */
export function useParam(name: string): string | null {
  return useSyncExternalStore(
    subscribe,
    () => new URLSearchParams(location.search).get(name),
    () => null,
  );
}
export const setParam = (name: string, value: string | null) => {
  const p = new URLSearchParams(location.search);
  if (value === null) p.delete(name);
  else p.set(name, value);
  history.replaceState(null, "", p.size ? `?${p}` : location.pathname);
};
