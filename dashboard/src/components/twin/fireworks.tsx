"use client";

import { create } from "zustand";

import { u } from "./twin";

const useShow = create<{ n: number; on: boolean }>(() => ({ n: 0, on: false }));
let end: ReturnType<typeof setTimeout> | undefined;

/** Fireworks over the twin, as the device shows them. */
export function setFireworks(on: boolean) {
  clearTimeout(end);
  useShow.setState((s) => ({ on, n: s.n + 1 }));
  if (on) end = setTimeout(() => useShow.setState({ on: false }), 15_000);
}
export const useFireworks = () => useShow((s) => s.on);

const BURSTS = [
  { x: 180, y: 210, color: "#ffd02e", at: 0 },
  { x: 520, y: 170, color: "#5fdcff", at: 0.3 },
  { x: 350, y: 330, color: "#ff5b8a", at: 0.6 },
  { x: 560, y: 420, color: "#35d97c", at: 0.85 },
  { x: 150, y: 460, color: "#ff9040", at: 1.1 },
];

export function Fireworks() {
  const { on, n } = useShow();
  if (!on) return null;
  return (
    <div key={n} className="absolute inset-0 z-1 appear bg-black/75">
      {BURSTS.map((b) =>
        Array.from({ length: 16 }, (_, i) => {
          const angle = (i / 16) * 2 * Math.PI;
          const r = i % 2 ? 175 : 110;
          return (
            <span
              key={`${b.x}-${i}`}
              className="absolute rounded-full opacity-0"
              style={
                {
                  left: u(b.x),
                  top: u(b.y),
                  width: u(16),
                  height: u(16),
                  background: b.color,
                  "--dx": u(Math.cos(angle) * r),
                  "--dy": u(Math.sin(angle) * r + 26),
                  animation: `spark 1.5s ${b.at}s cubic-bezier(0.1, 0.8, 0.3, 1) infinite`,
                } as React.CSSProperties
              }
            />
          );
        }),
      )}
    </div>
  );
}
