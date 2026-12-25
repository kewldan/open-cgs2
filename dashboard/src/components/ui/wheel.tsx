"use client";

import { useEffect, useRef } from "react";

import { cx } from "./cx";

const ITEM = 48;
const REPEAT = 7;

/** A column that spins under the finger and stops on a value. */
function Wheel({
  count,
  value,
  onChange,
  label,
}: {
  count: number;
  value: number;
  onChange: (value: number) => void;
  label: string;
}) {
  const box = useRef<HTMLDivElement>(null);
  const settle = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const shown = useRef(-1);
  const middle = Math.floor(REPEAT / 2) * count;

  // Every row is turned by how far it is from the middle.
  const paint = () => {
    const el = box.current;
    if (!el) return;
    const at = el.scrollTop / ITEM;
    const rows = el.firstElementChild!.children;
    for (let i = Math.max(0, Math.floor(at) - 4); i <= Math.min(rows.length - 1, at + 5); i++) {
      const d = i - at;
      const row = rows[i] as HTMLElement;
      row.style.transform = `rotateX(${(-d * 21).toFixed(1)}deg) scale(${(1.12 - Math.min(1, Math.abs(d)) * 0.3).toFixed(3)})`;
      row.style.opacity = String(Math.max(0.12, 1 - Math.abs(d) * 0.42));
    }
  };
  const go = (row: number, smooth: boolean) =>
    box.current?.scrollTo({ top: row * ITEM, behavior: smooth ? "smooth" : "instant" });

  useEffect(() => {
    if (shown.current !== value) {
      shown.current = value;
      go(middle + value, false);
    }
    paint();
  }, [value, middle]);
  useEffect(() => () => clearTimeout(settle.current), []);

  const onScroll = () => {
    requestAnimationFrame(paint);
    clearTimeout(settle.current);
    settle.current = setTimeout(() => {
      const el = box.current;
      if (!el) return;
      const row = Math.round(el.scrollTop / ITEM);
      const v = ((row % count) + count) % count;
      shown.current = v;
      // Back to the middle copy, unseen, so that it never runs out.
      if (Math.abs(row - (middle + v)) >= count) go(middle + v, false);
      if (v !== value) onChange(v);
    }, 110);
  };
  const turn = (d: number) => {
    const v = (value + d + count) % count;
    onChange(v);
  };
  return (
    <div
      ref={box}
      role="spinbutton"
      tabIndex={0}
      aria-label={label}
      aria-valuenow={value}
      aria-valuemin={0}
      aria-valuemax={count - 1}
      aria-valuetext={String(value).padStart(2, "0")}
      onScroll={onScroll}
      onKeyDown={(e) => {
        const d = { ArrowUp: -1, ArrowDown: 1, PageUp: -10, PageDown: 10 }[e.key];
        if (!d) return;
        e.preventDefault();
        turn(d);
      }}
      data-base-ui-swipe-ignore
      className="relative no-bar h-60 w-24 snap-y snap-mandatory overflow-y-auto overscroll-contain rounded-2xl short:h-36"
      style={{ perspective: 500 }}
    >
      <div className="py-24 short:py-12">
        {Array.from({ length: count * REPEAT }, (_, i) => (
          <div
            key={i}
            aria-hidden
            className="grid h-12 snap-center place-items-center num text-[44px] leading-none tabular will-change-transform"
            style={{ opacity: 0.12 }}
          >
            {/* A tap brings a value to the middle. */}
            <button type="button" tabIndex={-1} onClick={() => go(i, true)} className="size-full">
              {String(i % count).padStart(2, "0")}
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}

export function TimeWheel({
  hour,
  minute,
  onChange,
  className,
}: {
  hour: number;
  minute: number;
  onChange: (hour: number, minute: number) => void;
  className?: string;
}) {
  return (
    <div className={cx("relative flex items-center justify-center gap-1", className)} role="group" aria-label="Время">
      <span aria-hidden className="absolute inset-x-0 top-1/2 h-14 -translate-y-1/2 rounded-2xl bg-panel-2" />
      <Wheel count={24} value={hour} onChange={(h) => onChange(h, minute)} label="Часы" />
      <span aria-hidden className="relative -mt-1.5 num text-[44px]">
        :
      </span>
      <Wheel count={60} value={minute} onChange={(m) => onChange(hour, m)} label="Минуты" />
    </div>
  );
}
