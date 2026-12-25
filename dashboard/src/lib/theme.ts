"use client";

import { useSyncExternalStore } from "react";

export type Theme = "dark" | "light" | "system";
const KEY = "cgs2-theme";
const listeners = new Set<() => void>();

export function setTheme(theme: Theme) {
  localStorage.setItem(KEY, theme);
  apply();
  listeners.forEach((f) => f());
}
export function apply() {
  const t = localStorage.getItem(KEY);
  const light = t === "light" || (t === "system" && matchMedia("(prefers-color-scheme: light)").matches);
  document.documentElement.dataset.theme = light ? "light" : "dark";
  document.querySelector('meta[name="theme-color"]')?.setAttribute("content", light ? "#e8ebee" : "#000000");
}
export function useTheme(): Theme {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f);
      const m = matchMedia("(prefers-color-scheme: light)");
      m.addEventListener("change", apply);
      return () => {
        listeners.delete(f);
        m.removeEventListener("change", apply);
      };
    },
    () => (localStorage.getItem(KEY) as Theme | null) ?? "dark",
    () => "dark",
  );
}
/** Before the first paint, so that the light theme does not flash dark. */
export const THEME_SCRIPT = `try{var t=localStorage.getItem("${KEY}");document.documentElement.dataset.theme=t==="light"||t==="system"&&matchMedia("(prefers-color-scheme: light)").matches?"light":"dark"}catch(e){}`;
