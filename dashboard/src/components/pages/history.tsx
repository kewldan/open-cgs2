"use client";

import { ChartSpline, RefreshCw, Table2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useMemo, useState } from "react";

import { levelColor, type Metric, METRIC_ORDER, METRICS, zoneOf } from "@/lib/air";
import type { HistoryRange } from "@/lib/api";
import { num } from "@/lib/format";
import { type Point, RANGES, series, stats } from "@/lib/history";
import { useDoc } from "@/lib/store";
import { useHistory } from "@/lib/use-history";
import { setParam, useParam } from "@/lib/use-url";

import { LineChart } from "../charts/line-chart";
import { Button } from "../ui/button";
import { Segmented } from "../ui/controls";
import { cx } from "../ui/cx";
import { Empty, PageTitle } from "../ui/layout";
import { Ticker } from "../ui/ticker";

export function HistoryPage() {
  const asked = useParam("m");
  const [picked, setPicked] = useState<Metric | null>(null);
  const metric = picked ?? METRIC_ORDER.find((m) => m === asked) ?? "co2";
  const [range, setRange] = useState<HistoryRange>("24h");
  const [table, setTable] = useState(false);
  const { data, stale, error, retry } = useHistory(range);
  const { timezone } = useDoc("system");

  const all = useMemo(
    () =>
      Object.fromEntries(METRIC_ORDER.map((m) => [m, data ? series(data, m, 180) : []])) as Record<
        Metric,
        (Point | null)[]
      >,
    [data],
  );
  const [from, to] = useMemo(() => {
    const t = data?.columns.indexOf("time") ?? 0;
    return [data?.rows[0]?.[t] ?? 0, data?.rows.at(-1)?.[t] ?? 1];
  }, [data]);
  const show = (m: Metric) => {
    setPicked(m);
    setParam("m", m);
  };

  return (
    <>
      <PageTitle>История</PageTitle>
      <div className="mb-6 flex rise flex-wrap items-center gap-3">
        <Segmented
          label="Период"
          value={range}
          onChange={setRange}
          options={RANGES.map((r) => ({ value: r.id, name: r.name }))}
          className="w-full @lg:w-auto"
        />
        <Button
          look={table ? "solid" : "tonal"}
          aria-pressed={table}
          onClick={() => setTable(!table)}
          className="ml-auto @max-lg:hidden"
        >
          <Table2 className="size-4" /> Таблица
        </Button>
      </div>
      {error && !data ? (
        <Empty
          icon={<ChartSpline />}
          title="История не загрузилась"
          action={
            <Button onClick={retry}>
              <RefreshCw className="size-4" /> Ещё раз
            </Button>
          }
        >
          {error}
        </Empty>
      ) : !data ? (
        <div className="space-y-4" aria-busy="true">
          <div className="h-24 w-64 skeleton rounded-2xl" />
          <div className="h-[340px] skeleton rounded-[32px]" />
        </div>
      ) : !data.rows.length ? (
        <Empty icon={<ChartSpline />} title="Пока пусто">
          Показания появятся здесь, как только устройство немного поработает.
        </Empty>
      ) : (
        <div
          className={cx(
            "grid gap-x-10 gap-y-8 transition-opacity duration-300 @3xl:grid-cols-[minmax(0,1fr)_clamp(230px,27cqi,320px)]",
            stale && "opacity-45",
          )}
        >
          <div className="min-w-0">
            <Main metric={metric} points={all[metric]} from={from} to={to} timeZone={timezone} range={range} />
            <Button
              look={table ? "solid" : "tonal"}
              aria-pressed={table}
              onClick={() => setTable(!table)}
              className="mt-4 @lg:hidden"
            >
              <Table2 className="size-4" /> Таблица
            </Button>
            {table && <DataTable metric={metric} points={all[metric]} timeZone={timezone} />}
          </div>
          <ul className="grid grid-cols-1 content-start gap-1 @md:grid-cols-2 @3xl:grid-cols-1" aria-label="Показатели">
            {METRIC_ORDER.map((m, i) => {
              const s = stats(all[m]);
              const on = m === metric;
              return (
                <li key={m} className="min-w-0 rise" style={{ "--i": i + 2 } as React.CSSProperties}>
                  <button
                    type="button"
                    aria-pressed={on}
                    onClick={() => show(m)}
                    className="relative flex h-19 w-full press items-center gap-4 rounded-3xl px-4 text-left"
                  >
                    {on && <motion.span layoutId="metric" className="absolute inset-0 rounded-3xl glass" />}
                    <span className="relative w-24 shrink-0">
                      <span className="block text-[13px] text-soft">{METRICS[m].short}</span>
                      <span className="num text-[26px] leading-tight tabular">
                        {s ? num(s.avg, METRICS[m].digits) : "—"}
                      </span>
                    </span>
                    <LineChart
                      small
                      metric={m}
                      points={all[m]}
                      from={from}
                      to={to}
                      timeZone={timezone}
                      className="relative h-11 min-w-0 flex-1"
                    />
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </>
  );
}

function Main({
  metric,
  points,
  from,
  to,
  timeZone,
  range,
}: {
  metric: Metric;
  points: (Point | null)[];
  from: number;
  to: number;
  timeZone: string;
  range: HistoryRange;
}) {
  const info = METRICS[metric];
  const s = stats(points);
  const list = points.filter((p) => p !== null);
  const good =
    info.zones.length && list.length
      ? list.filter((p) => zoneOf(metric, p.v)?.level === "good").length / list.length
      : null;
  return (
    <section aria-label={info.name}>
      <div className="mb-4 flex flex-wrap items-end gap-x-10 gap-y-3">
        <div className="min-w-56 flex-1">
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.div
              key={metric}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -10 }}
            >
              <h2 className="text-[19px] font-medium">{info.name}</h2>
              <p className="text-[14px] text-muted">{info.about}</p>
            </motion.div>
          </AnimatePresence>
        </div>
        {s && (
          <dl className="flex gap-7">
            {(
              [
                ["Мин.", s.min],
                ["Среднее", s.avg],
                ["Макс.", s.max],
              ] as const
            ).map(([name, v]) => (
              <div key={name}>
                <dt className="text-[13px] text-muted">{name}</dt>
                <dd className="mt-1 text-[34px]">
                  <Ticker className="num font-light" text={num(v, info.digits)} />
                </dd>
                <dd
                  className="mt-2 lamp w-7"
                  style={{ "--lamp": levelColor(zoneOf(metric, v)?.level ?? "none") } as React.CSSProperties}
                />
              </div>
            ))}
          </dl>
        )}
      </div>
      {s ? (
        <LineChart
          metric={metric}
          points={points}
          from={from}
          to={to}
          timeZone={timeZone}
          className="h-[clamp(230px,48dvh,470px)] short:h-[210px]"
        />
      ) : (
        <Empty icon={<ChartSpline />} title="За этот период данных нет" />
      )}
      {good !== null && (
        <div className="mt-5">
          <Shares metric={metric} points={list} />
          <p className="mt-3 text-[14px] text-soft">
            {Math.round(good * 100)} % времени за {RANGES.find((r) => r.id === range)?.full} показатель был в норме.
          </p>
        </div>
      )}
    </section>
  );
}

/** How the time was split between the levels. */
function Shares({ metric, points }: { metric: Metric; points: Point[] }) {
  const parts = METRICS[metric].zones
    .map((z) => ({ ...z, n: points.filter((p) => zoneOf(metric, p.v) === z).length / points.length }))
    .filter((z) => z.n > 0);
  return (
    <div>
      <div className="flex h-2 gap-0.5" aria-hidden>
        {parts.map((z) => (
          <motion.span
            key={z.name}
            layout
            className="h-full rounded-full"
            style={{ width: `${z.n * 100}%`, background: levelColor(z.level) }}
          />
        ))}
      </div>
      <ul className="mt-2.5 flex flex-wrap gap-x-5 gap-y-1 text-[13.5px] text-soft">
        {parts.map((z) => (
          <li key={z.name} className="flex items-center gap-2">
            <span className="size-2 rounded-full" style={{ background: levelColor(z.level) }} aria-hidden /> {z.name}{" "}
            <span className="text-muted">{Math.max(1, Math.round(z.n * 100))} %</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

function DataTable({ metric, points, timeZone }: { metric: Metric; points: (Point | null)[]; timeZone: string }) {
  const { digits, name } = METRICS[metric];
  const list = points.filter((p) => p !== null).toReversed();
  return (
    <div
      role="region"
      aria-label={`${name}, таблица`}
      tabIndex={0}
      className="mt-6 max-h-96 appear overflow-auto rounded-2xl"
    >
      <table className="w-full text-left">
        <thead className="sticky top-0 bg-pop text-[13px] text-muted">
          <tr>
            {["Время", "Среднее", "Мин.", "Макс."].map((h) => (
              <th key={h} scope="col" className="px-3 py-2.5 font-normal">
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="divide-y divide-line tabular">
          {list.map((p) => (
            <tr key={p.t}>
              <td className="px-3 py-2 whitespace-nowrap text-soft">
                {new Date(p.t * 1000).toLocaleString("ru-RU", {
                  timeZone,
                  day: "2-digit",
                  month: "2-digit",
                  hour: "2-digit",
                  minute: "2-digit",
                })}
              </td>
              {[p.v, p.min, p.max].map((v, i) => (
                <td key={i} className="px-3 py-2">
                  {num(v, digits)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
