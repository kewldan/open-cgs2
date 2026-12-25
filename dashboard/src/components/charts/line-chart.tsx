"use client";

import { memo, useId } from "react";
import { create } from "zustand";

import { levelColor, type Metric, METRICS, zoneOf } from "@/lib/air";
import { num } from "@/lib/format";
import { nearest, niceTicks, type Point } from "@/lib/history";
import { useSize } from "@/lib/hooks";

import { cx } from "../ui/cx";

/** The moment under the finger, the same on every chart of the page. */
export const useHover = create<{ t: number | null }>(() => ({ t: null }));
const hover = (t: number | null) => useHover.setState({ t });

export interface ChartProps {
  metric: Metric;
  points: (Point | null)[];
  from: number;
  to: number;
  timeZone: string;
  /** Without axes, for the row of small ones. */
  small?: boolean;
  className?: string;
}

const PAD = { top: 26, bottom: 26, left: 2, right: 46 };

function scale(props: ChartProps, width: number, height: number) {
  const { points, from, to, small, metric } = props;
  const pad = small ? { top: 6, bottom: 4, left: 0, right: 6 } : PAD;
  let [min, max] = [Infinity, -Infinity];
  for (const p of points) if (p) [min, max] = [Math.min(min, p.min), Math.max(max, p.max)];
  if (!Number.isFinite(min)) [min, max] = [0, 1];
  // A flat line in the middle rather than noise blown up to the full height.
  const least = { co2: 200, temperature: 2, humidity: 10, pm25: 10, pm10: 10, tvoc: 30, noise: 10, illuminance: 50 }[
    metric
  ];
  if (max - min < least) {
    const mid = (min + max) / 2;
    [min, max] = [mid - least / 2, mid + least / 2];
    if (min < 0 && metric !== "temperature") [min, max] = [0, least];
  }
  const ticks = small ? [] : niceTicks(min, max, height < 240 ? 3 : 4);
  const [lo, hi] = small ? [min, max] : [ticks[0]!, ticks.at(-1)!];
  const w = Math.max(1, width - pad.left - pad.right);
  const h = Math.max(1, height - pad.top - pad.bottom);
  return {
    pad,
    ticks,
    lo,
    hi,
    w,
    h,
    x: (t: number) => pad.left + ((t - from) / (to - from || 1)) * w,
    y: (v: number) => pad.top + (1 - (v - lo) / (hi - lo || 1)) * h,
  };
}

const f = (n: number) => n.toFixed(1);

function runs(points: (Point | null)[]): Point[][] {
  const out: Point[][] = [[]];
  for (const p of points) {
    if (p) out.at(-1)!.push(p);
    else out.push([]);
  }
  return out.filter((r) => r.length);
}

function timeTicks(from: number, to: number, width: number, timeZone: string): { t: number; text: string }[] {
  const n = Math.max(2, Math.min(8, Math.floor(width / 84)));
  const span = to - from;
  const step =
    [
      3600,
      7200,
      10800,
      14400,
      21600,
      43200,
      86400,
      2 * 86400,
      5 * 86400,
      7 * 86400,
      14 * 86400,
      30.44 * 86400,
      61 * 86400,
      91 * 86400,
    ].find((s) => span / s <= n) ?? span / n;
  const format = new Intl.DateTimeFormat("ru-RU", {
    timeZone,
    ...(step < 86400
      ? { hour: "2-digit", minute: "2-digit" }
      : step < 30 * 86400
        ? { day: "numeric", month: "short" }
        : { month: "short" }),
  });
  const offset = zoneOffset(from, timeZone);
  const out = [];
  for (let t = Math.ceil((from + offset) / step) * step - offset; t <= to; t += step)
    out.push({ t, text: format.format(t * 1000).replace(".", "") });
  return out;
}
function zoneOffset(t: number, timeZone: string): number {
  const p = Object.fromEntries(
    new Intl.DateTimeFormat("en-US", { timeZone, hourCycle: "h23", hour: "numeric", minute: "numeric" })
      .formatToParts(t * 1000)
      .map((x) => [x.type, Number(x.value)]),
  );
  const d = new Date(t * 1000);
  return (((p.hour ?? 0) - d.getUTCHours()) * 60 + ((p.minute ?? 0) - d.getUTCMinutes())) * 60;
}

/** The line in the colours of its levels, with the spread behind it. */
const Plot = memo(function Plot({ width, height, ...props }: ChartProps & { width: number; height: number }) {
  const id = useId();
  const s = scale(props, width, height);
  const { metric, points, from, to, small, timeZone } = props;
  const zones = METRICS[metric].zones;
  const parts = runs(points);
  const line = parts
    .map((r) =>
      r.length === 1
        ? `M${f(s.x(r[0]!.t) - 1)},${f(s.y(r[0]!.v))}h2`
        : `M${r.map((p) => `${f(s.x(p.t))},${f(s.y(p.v))}`).join("L")}`,
    )
    .join("");
  const spread = points.some((p) => p && p.max > p.min);
  const band = spread
    ? parts
        .map(
          (r) =>
            `M${r.map((p) => `${f(s.x(p.t))},${f(s.y(p.max))}`).join("L")}L${[...r]
              .reverse()
              .map((p) => `${f(s.x(p.t))},${f(s.y(p.min))}`)
              .join("L")}Z`,
        )
        .join("")
    : "";
  const base = s.pad.top + s.h;
  const area = parts
    .map(
      (r) =>
        `M${f(s.x(r[0]!.t))},${base}L${r.map((p) => `${f(s.x(p.t))},${f(s.y(p.v))}`).join("L")}L${f(s.x(r.at(-1)!.t))},${base}Z`,
    )
    .join("");
  const last = points.findLast((p) => p !== null);
  const limits = small ? [] : zones.filter((z) => z.to > s.lo && z.to < s.hi);
  return (
    <svg width={width} height={height} aria-hidden className="absolute inset-0">
      <defs>
        <linearGradient id={`${id}c`} gradientUnits="userSpaceOnUse" x1="0" x2="0" y1={s.y(s.lo)} y2={s.y(s.hi)}>
          {zones.length === 0 && <stop stopColor="var(--ice)" />}
          {zones.flatMap((z, i) => {
            const at = (v: number) => Math.min(1, Math.max(0, (v - s.lo) / (s.hi - s.lo)));
            const color = levelColor(z.level);
            return [
              <stop key={`${z.name}a`} offset={i ? at(zones[i - 1]!.to) : 0} stopColor={color} />,
              <stop key={`${z.name}b`} offset={z.to === Infinity ? 1 : at(z.to)} stopColor={color} />,
            ];
          })}
        </linearGradient>
        <linearGradient id={`${id}m`} x1="0" x2="0" y1="0" y2="1">
          <stop stopColor="#fff" stopOpacity="0.2" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
        <mask id={`${id}f`}>
          <rect width={width} height={height} fill={`url(#${id}m)`} />
        </mask>
      </defs>
      {s.ticks.map((v) => (
        <g key={v}>
          <line x1={0} x2={s.pad.left + s.w} y1={s.y(v)} y2={s.y(v)} stroke="var(--line)" />
          <text x={width} y={s.y(v) + 4.5} textAnchor="end" className="fill-muted num text-[15px] tabular">
            {num(v, v % 1 ? 1 : 0)}
          </text>
        </g>
      ))}
      {!small &&
        timeTicks(from, to, s.w, timeZone).map(({ t, text }) => {
          const x = s.x(t);
          return x > 16 && x < s.w - 10 ? (
            <text key={t} x={x} y={height - 5} textAnchor="middle" className="fill-muted text-[12px]">
              {text}
            </text>
          ) : null;
        })}
      {spread ? (
        <path d={band} fill={`url(#${id}c)`} className="appear" opacity={0.17} />
      ) : (
        <path d={area} fill={`url(#${id}c)`} mask={`url(#${id}f)`} className="appear" />
      )}
      {limits.map((z) => (
        <g key={z.name}>
          <line
            x1={0}
            x2={s.pad.left + s.w}
            y1={s.y(z.to)}
            y2={s.y(z.to)}
            stroke="var(--muted)"
            strokeWidth={1.5}
            strokeDasharray="6 4"
            opacity={0.7}
          />
        </g>
      ))}
      <path
        key={`${metric}${from}`}
        d={line}
        pathLength={1}
        fill="none"
        stroke={`url(#${id}c)`}
        strokeWidth={2}
        strokeLinejoin="round"
        strokeLinecap="round"
        strokeDasharray={1}
        style={{ animation: "draw 1s var(--ease-glide) backwards" }}
      />
      {limits.map((z) => (
        <text
          key={z.name}
          x={4}
          y={s.y(z.to) - 6}
          className="fill-soft text-[12px]"
          stroke="var(--bg)"
          strokeWidth={5}
          paintOrder="stroke"
        >
          {zones[zones.indexOf(z) + 1]?.name} от {num(z.to, z.to % 1 ? 1 : 0)}
        </text>
      ))}
      {last && (
        <circle
          cx={s.x(last.t)}
          cy={s.y(last.v)}
          r={small ? 3 : 4.5}
          fill={levelColor(zoneOf(metric, last.v)?.level ?? "none")}
          stroke="var(--bg)"
          strokeWidth={2}
        />
      )}
    </svg>
  );
});

export function LineChart({ className, ...props }: ChartProps) {
  const [ref, { width, height }] = useSize<HTMLDivElement>();
  const { metric, points, from, to, small, timeZone } = props;
  const s = scale(props, width, height);
  const move = (e: React.PointerEvent<HTMLDivElement>) => {
    const x = e.clientX - e.currentTarget.getBoundingClientRect().left;
    hover(Math.min(to, Math.max(from, from + ((x - s.pad.left) / s.w) * (to - from))));
  };
  const info = METRICS[metric];
  const list = points.filter((p) => p !== null);
  return (
    <div
      ref={ref}
      className={cx("relative w-full touch-pan-y rounded-xl select-none", !small && "cursor-crosshair", className)}
      {...(small
        ? { "aria-hidden": true }
        : {
            role: "slider",
            tabIndex: 0,
            "aria-label": `График: ${info.name}. Стрелки двигают указатель.`,
            "aria-valuemin": 0,
            "aria-valuemax": Math.max(0, list.length - 1),
            "aria-valuenow": Math.max(0, list.length - 1),
            onPointerDown: (e: React.PointerEvent<HTMLDivElement>) => {
              if (e.pointerType !== "mouse") e.currentTarget.setPointerCapture(e.pointerId);
              move(e);
            },
            onPointerMove: move,
            onPointerLeave: () => hover(null),
            onPointerCancel: () => hover(null),
            onBlur: () => hover(null),
            onKeyDown: (e: React.KeyboardEvent) => {
              const d = { ArrowLeft: -1, ArrowRight: 1, PageUp: -10, PageDown: 10 }[e.key];
              if (e.key === "Escape") hover(null);
              if (!d || !list.length) return;
              e.preventDefault();
              const at = useHover.getState().t;
              const i = at === null ? list.length - (d < 0 ? 0 : 1) : list.indexOf(nearest(list, at)!);
              hover(list[Math.min(list.length - 1, Math.max(0, i + d))]!.t);
            },
          })}
    >
      {width > 0 && height > 0 && (
        <>
          <Plot {...props} width={width} height={height} />
          <Crosshair
            metric={metric}
            points={points}
            x={s.x}
            y={s.y}
            top={s.pad.top}
            height={s.h}
            width={width}
            small={!!small}
            timeZone={timeZone}
          />
        </>
      )}
    </div>
  );
}

function Crosshair({
  metric,
  points,
  x,
  y,
  top,
  height,
  width,
  small,
  timeZone,
}: {
  metric: Metric;
  points: (Point | null)[];
  x: (t: number) => number;
  y: (v: number) => number;
  top: number;
  height: number;
  width: number;
  small: boolean;
  timeZone: string;
}) {
  const t = useHover((s) => s.t);
  if (t === null) return null;
  const p = nearest(points, t);
  if (!p) return null;
  const info = METRICS[metric];
  const zone = zoneOf(metric, p.v);
  const [px, py] = [x(p.t), y(p.v)];
  return (
    <div aria-hidden={small} className="pointer-events-none absolute inset-0">
      {!small && (
        <span className="absolute left-0 w-px bg-muted" style={{ top, height, transform: `translateX(${px}px)` }} />
      )}
      <span
        className={cx(
          "absolute top-0 left-0 rounded-full border-2 border-bg",
          small ? "-mt-1 -ml-1 size-2" : "-mt-[7px] -ml-[7px] size-3.5",
        )}
        style={{ background: levelColor(zone?.level ?? "none"), transform: `translate(${px}px, ${py}px)` }}
      />
      {!small && (
        <div
          role="status"
          className="pop absolute top-0 left-0 w-max rounded-2xl px-3.5 py-2 !transition-none"
          style={{
            transform: `translate(clamp(0px, ${px}px - 50%, ${width}px - 100%), ${py > 100 ? 0 : height - 46}px)`,
          }}
        >
          <p className="flex items-baseline gap-1.5">
            <span className="num text-[26px] leading-none tabular">{num(p.v, info.digits)}</span>
            <span className="text-[13px] text-muted">{info.unit}</span>
            {zone && <span className="ml-1 text-[13px] text-soft">{zone.name}</span>}
          </p>
          <p className="mt-1 text-[12.5px] whitespace-nowrap text-muted">
            {new Date(p.t * 1000).toLocaleString("ru-RU", {
              timeZone,
              day: "numeric",
              month: "short",
              hour: "2-digit",
              minute: "2-digit",
            })}
            {p.max > p.min && ` · ${num(p.min, info.digits)}–${num(p.max, info.digits)}`}
          </p>
        </div>
      )}
    </div>
  );
}

/** A plain line of recent values. */
export const Spark = memo(function Spark({
  values,
  color,
  className,
}: {
  values: number[];
  color: string;
  className?: string;
}) {
  if (values.length < 2) return <span className={className} />;
  let [min, max] = [Math.min(...values), Math.max(...values)];
  if (max - min < 1e-6) [min, max] = [min - 1, max + 1];
  const d = values
    .map(
      (v, i) => `${((i / (values.length - 1)) * 100).toFixed(1)},${(28 - ((v - min) / (max - min)) * 26).toFixed(1)}`,
    )
    .join("L");
  return (
    <svg viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden className={cx("overflow-visible", className)}>
      <path
        d={`M${d}`}
        fill="none"
        stroke={color}
        strokeWidth={2}
        vectorEffect="non-scaling-stroke"
        strokeLinejoin="round"
        strokeLinecap="round"
      />
    </svg>
  );
});
