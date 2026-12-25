"use client";

import { useEffect, useRef, useState, useSyncExternalStore } from "react";

// One clock for everything that shows the time; stopped in a hidden tab.
let now = 0;
const listeners = new Set<() => void>();
let clock: ReturnType<typeof setInterval> | undefined;
const tick = () => {
  if (document.hidden) return;
  now = Date.now();
  listeners.forEach((f) => f());
};
function subscribe(f: () => void) {
  listeners.add(f);
  if (!clock) {
    now = Date.now();
    clock = setInterval(tick, 1000);
    document.addEventListener("visibilitychange", tick);
  }
  return () => {
    listeners.delete(f);
    if (!listeners.size) {
      clearInterval(clock);
      clock = undefined;
      document.removeEventListener("visibilitychange", tick);
    }
  };
}
/** The time, rounded down to `step` ms so that nothing redraws in between; 0 before the page is live. */
export function useNow(step = 1000): number {
  return useSyncExternalStore(
    subscribe,
    () => Math.floor((now || (now = Date.now())) / step) * step,
    () => 0,
  );
}

export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (f) => {
      const m = matchMedia(query);
      m.addEventListener("change", f);
      return () => m.removeEventListener("change", f);
    },
    () => matchMedia(query).matches,
    () => false,
  );
}
export const useDesktop = () => useMedia("(min-width: 1024px)");

export function useSize<T extends Element>() {
  const ref = useRef<T>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  useEffect(() => {
    if (!ref.current) return;
    const o = new ResizeObserver(([e]) => {
      if (e) setSize({ width: Math.round(e.contentRect.width), height: Math.round(e.contentRect.height) });
    });
    o.observe(ref.current);
    return () => o.disconnect();
  }, []);
  return [ref, size] as const;
}

/** Whether the element is on the screen, to stop what moves when it is not. */
export function useVisible<T extends Element>() {
  const ref = useRef<T>(null);
  const [visible, setVisible] = useState(true);
  useEffect(() => {
    if (!ref.current) return;
    const o = new IntersectionObserver(([e]) => e && setVisible(e.isIntersecting));
    o.observe(ref.current);
    return () => o.disconnect();
  }, []);
  return [ref, visible] as const;
}
