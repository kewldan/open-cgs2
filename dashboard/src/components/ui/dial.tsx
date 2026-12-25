"use client";

import { Moon, Sun } from "lucide-react";
import { useRef, useState } from "react";

import { duration } from "@/lib/format";
import { DAY, formatTime, parseTime, type Range, rangeLength } from "@/lib/time";

import { cx } from "./cx";

const R = 100;
const STEP = 5;
const point = (minute: number, r: number) => {
  const a = (minute / DAY) * 2 * Math.PI - Math.PI / 2;
  return [Math.cos(a) * r, Math.sin(a) * r] as const;
};

/** A range of the day on a 24-hour face: drag either end, or the arc to move both. */
export function Dial({
  value,
  onChange,
  label,
  now,
  disabled,
  color = "var(--ice)",
  className,
}: {
  value: Range;
  onChange: (value: Range) => void;
  label: string;
  /** The minute of the day it is on the device. */
  now?: number;
  disabled?: boolean;
  color?: string;
  className?: string;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<{ what: "from" | "to" | "both"; grab: number; from: number; length: number } | null>(null);
  const [held, setHeld] = useState<string | null>(null);
  const from = parseTime(value.from) ?? 0;
  const to = parseTime(value.to) ?? 0;
  const length = rangeLength(value);

  const minuteAt = (e: React.PointerEvent) => {
    const box = svg.current!.getBoundingClientRect();
    const a = Math.atan2(e.clientY - box.top - box.height / 2, e.clientX - box.left - box.width / 2) + Math.PI / 2;
    return ((a / (2 * Math.PI)) * DAY + DAY) % DAY;
  };
  const snap = (m: number) => Math.round(m / STEP) * STEP;
  const start = (what: "from" | "to" | "both", e: React.PointerEvent<SVGElement>) => {
    if (disabled) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { what, grab: minuteAt(e), from, length };
    setHeld(what);
  };
  const move = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const m = minuteAt(e);
    if (d.what === "both") {
      const begin = snap(d.from + m - d.grab);
      onChange({ from: formatTime(begin), to: formatTime(begin + d.length) });
    } else {
      const t = formatTime(snap(m));
      // The ends may touch no closer than a step: an empty range would mean nothing.
      if (t !== (d.what === "from" ? value.to : value.from)) onChange({ ...value, [d.what]: t });
    }
  };
  const end = () => {
    drag.current = null;
    setHeld(null);
  };
  const key = (what: "from" | "to", e: React.KeyboardEvent) => {
    const d = { ArrowUp: STEP, ArrowRight: STEP, ArrowDown: -STEP, ArrowLeft: -STEP, PageUp: 60, PageDown: -60 }[e.key];
    if (!d || disabled) return;
    e.preventDefault();
    const t = formatTime((what === "from" ? from : to) + d);
    if (t !== (what === "from" ? value.to : value.from)) onChange({ ...value, [what]: t });
  };
  const [x1, y1] = point(from, R);
  const [x2, y2] = point(from + length, R);
  const arc = `M${x1.toFixed(2)},${y1.toFixed(2)}A${R},${R} 0 ${length > DAY / 2 ? 1 : 0} 1 ${x2.toFixed(2)},${y2.toFixed(2)}`;
  const handle = (what: "from" | "to", minute: number, name: string) => {
    const [x, y] = point(minute, R);
    const Icon = what === "from" ? Moon : Sun;
    return (
      <g
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label={`${label}: ${name}`}
        aria-valuemin={0}
        aria-valuemax={DAY - STEP}
        aria-valuenow={minute}
        aria-valuetext={formatTime(minute)}
        aria-disabled={disabled}
        onPointerDown={(e) => start(what, e)}
        onPointerMove={move}
        onPointerUp={end}
        onPointerCancel={end}
        onKeyDown={(e) => key(what, e)}
        className="group cursor-grab touch-none outline-none active:cursor-grabbing"
        style={{ transform: `translate(${x}px, ${y}px)` }}
      >
        <circle r={27} fill="transparent" />
        <g className={cx("transition-transform duration-300 ease-spring", held === what && "scale-120")}>
          <circle
            r={15.5}
            fill="none"
            stroke="var(--ice)"
            strokeWidth={2}
            className="opacity-0 group-focus-visible:opacity-100"
          />
          <circle r={12} fill="#fff" />
          <Icon x={-6.5} y={-6.5} width={13} height={13} color="#111" strokeWidth={2.4} />
        </g>
      </g>
    );
  };
  return (
    <div
      className={cx(
        "relative mx-auto aspect-square w-full max-w-[320px] transition-opacity duration-300",
        disabled && "opacity-40 grayscale",
        className,
      )}
      role="group"
      aria-label={label}
    >
      <svg ref={svg} viewBox="-132 -132 264 264" className="size-full overflow-visible select-none">
        <circle r={R} fill="none" stroke="var(--panel-2)" strokeWidth={26} />
        {Array.from({ length: 48 }, (_, i) => {
          const [ax, ay] = point(i * 30, 80);
          const [bx, by] = point(i * 30, i % 2 ? 77.5 : 74);
          return (
            <line
              key={i}
              x1={ax}
              y1={ay}
              x2={bx}
              y2={by}
              stroke="var(--muted)"
              strokeWidth={1}
              opacity={i % 12 === 0 ? 1 : 0.4}
            />
          );
        })}
        {[0, 6, 12, 18].map((h) => {
          const [x, y] = point(h * 60, 61);
          return (
            <text key={h} x={x} y={y + 5} textAnchor="middle" className="fill-muted num text-[17px]">
              {h}
            </text>
          );
        })}
        <path
          d={arc}
          fill="none"
          stroke={disabled ? "var(--panel-3)" : color}
          strokeWidth={26}
          strokeLinecap="round"
          className="cursor-grab touch-none active:cursor-grabbing"
          onPointerDown={(e) => start("both", e)}
          onPointerMove={move}
          onPointerUp={end}
          onPointerCancel={end}
        />
        {now !== undefined && (
          <line
            x1={0}
            x2={0}
            y1={-114}
            y2={-86}
            stroke="var(--fg)"
            strokeWidth={2}
            style={{ transform: `rotate(${(now / DAY) * 360}deg)` }}
            className="pointer-events-none"
          />
        )}
        {handle("from", from, "начало")}
        {handle("to", to, "конец")}
      </svg>
      <div className="pointer-events-none absolute inset-0 grid place-content-center text-center">
        <p className="num text-[32px] leading-[1.05] tabular">
          {value.from}
          <br />
          {value.to}
        </p>
        <p className="mt-0.5 text-[12.5px] text-muted">{duration(length)}</p>
      </div>
    </div>
  );
}
