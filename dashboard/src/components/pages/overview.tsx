"use client";

import {
  AlarmClock,
  Fan,
  MessageCircle,
  Monitor,
  MoonStar,
  PartyPopper,
  Plug,
  Square,
  Sunrise,
  Volume2,
  Wind,
} from "lucide-react";
import Link from "next/link";
import { useMemo } from "react";

import { airLevel, airPhrase, levelColor, type Metric, METRIC_ORDER, METRICS, zoneOf } from "@/lib/air";
import { duration, num } from "@/lib/format";
import { series } from "@/lib/history";
import { useNow } from "@/lib/hooks";
import { OFFLINE, run, toggleSound, useDoc, useOnline, useStore } from "@/lib/store";
import { DAY, formatTime, minutesUntil, parseRange, parseTime, wallClock } from "@/lib/time";
import { useHistory } from "@/lib/use-history";

import { Spark } from "../charts/line-chart";
import { fireworks, openMessage } from "../shell/actions";
import { setFireworks, useFireworks } from "../twin/fireworks";
import { Twin } from "../twin/twin";
import { cx } from "../ui/cx";
import { Ticker } from "../ui/ticker";

export function OverviewPage() {
  const sensors = useStore((s) => s.state.sensors);
  const { level, cause } = airLevel(sensors);
  const phrase = airPhrase(level, cause);
  const on = useStore((s) => s.state.screen?.on !== false);
  const online = useOnline();
  return (
    <div className="grid gap-x-12 gap-y-9 @xl:grid-cols-[minmax(0,5fr)_minmax(0,6fr)] @5xl:grid-cols-[minmax(0,440px)_minmax(0,1fr)] @5xl:gap-x-18">
      <div className="mx-auto w-full max-w-[360px] @xl:sticky @xl:top-8 @xl:max-w-[440px] @xl:self-start">
        <Twin />
        <p className="mt-4 appear text-center text-[13px] text-muted">
          {!online ? "Нет связи с экраном" : on ? "Экран прямо сейчас" : "Экран выключен"}
        </p>
        <div className="mt-6 hidden @xl:block">
          <Actions />
        </div>
      </div>
      <div className="min-w-0">
        <header className="-order-1 mb-8 rise @xl:mb-10">
          <h1
            key={phrase.title}
            className="appear text-[clamp(32px,7cqi,60px)] leading-[1.02] font-medium tracking-[-0.03em]"
          >
            {phrase.title}
          </h1>
          <p className="mt-2 text-[17px] text-soft">
            {online ? phrase.hint : "Это последние показания: устройство не в сети."}
          </p>
        </header>
        <div className="mb-9 @xl:hidden">
          <Actions />
        </div>
        <Readings />
        <Next />
      </div>
    </div>
  );
}

function Actions() {
  const online = useOnline();
  const screenOn = useStore((s) => s.state.screen?.on !== false);
  const plug = useStore((s) => s.state.plug);
  const sound = useStore((s) => s.sound);
  const show = useFireworks();
  return (
    <section
      aria-label="Быстрые действия"
      className="grid rise grid-cols-6 gap-2"
      style={{ "--i": 2 } as React.CSSProperties}
      title={online ? undefined : OFFLINE}
    >
      <Toggle
        on={screenOn && online}
        disabled={!online}
        icon={<Monitor />}
        name="Экран"
        note={screenOn ? "Включён" : "Выключен"}
        onClick={() => void run("screen", { on: !screenOn })}
      />
      {plug?.paired ? (
        <Toggle
          on={!!plug.on && online}
          disabled={!online}
          icon={<Plug />}
          name="Розетка"
          note={plug.on ? `${num(plug.watts, 1)} Вт` : "Выключена"}
          onClick={() => void run("plug", { on: !plug.on })}
        />
      ) : (
        <Link href="/plug/" className="col-span-3 flex h-19 press items-center gap-3 rounded-3xl bg-panel-2 px-4">
          <Plug className="size-5 text-muted" aria-hidden /> <span>Подключить розетку</span>
        </Link>
      )}
      <Small icon={<MessageCircle />} name="Сообщение" onClick={openMessage} />
      <Small
        icon={sound === "alert" ? <Square /> : <Volume2 />}
        name={sound === "alert" ? "Стоп" : "Звук"}
        off={!online}
        active={sound === "alert"}
        onClick={() => void toggleSound("alert", { kind: "alert" })}
      />
      <Small
        icon={<PartyPopper />}
        name={show ? "Хватит" : "Салют"}
        off={!online}
        active={show}
        onClick={() => (show ? (setFireworks(false), void run("fireworks", { on: false })) : void fireworks(true))}
      />
    </section>
  );
}

function Toggle({
  on,
  disabled,
  icon,
  name,
  note,
  onClick,
}: {
  on: boolean;
  disabled: boolean;
  icon: React.ReactNode;
  name: string;
  note: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={name}
      aria-disabled={disabled || undefined}
      onClick={onClick}
      className={cx(
        "relative col-span-3 flex h-19 min-w-0 press items-center gap-3 overflow-hidden rounded-3xl bg-panel-2 px-4 text-left aria-disabled:opacity-45 [&_svg]:size-5",
        on ? "text-bg" : "text-fg",
      )}
    >
      <span
        aria-hidden
        className={cx(
          "absolute inset-0 origin-left bg-fg transition-transform duration-500 ease-glide",
          on ? "scale-x-100" : "scale-x-0",
        )}
      />
      <span className="relative shrink-0">{icon}</span>
      <span className="relative min-w-0">
        <span className="block font-medium">{name}</span>
        <span className="block truncate text-[13px] opacity-65">{note}</span>
      </span>
    </button>
  );
}

function Small({
  icon,
  name,
  onClick,
  off,
  active,
}: {
  icon: React.ReactNode;
  name: string;
  onClick: () => void;
  off?: boolean;
  active?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-disabled={off || undefined}
      className={cx(
        "col-span-2 flex h-17 min-w-0 press flex-col items-center justify-center gap-1 rounded-3xl text-[13px] aria-disabled:opacity-45 [&_svg]:size-5",
        active ? "bg-ice text-on-ice" : "bg-panel hover:bg-panel-2",
      )}
    >
      {icon}
      <span className="max-w-full truncate">{name}</span>
    </button>
  );
}

function Readings() {
  const { data } = useHistory("24h");
  const lines = useMemo(
    () =>
      Object.fromEntries(
        METRIC_ORDER.map((m) => [
          m,
          data
            ? series(data, m, 60)
                .filter((p) => p !== null)
                .map((p) => p.v)
            : [],
        ]),
      ),
    [data],
  );
  return (
    <section aria-label="Показания" className="grid grid-cols-6 border-t border-line">
      {METRIC_ORDER.map((m, i) => (
        <Reading key={m} metric={m} values={lines[m] ?? []} i={i} />
      ))}
    </section>
  );
}

const SPAN: Partial<Record<Metric, string>> = {
  co2: "col-span-6",
  pm25: "col-span-3 @3xl:col-span-2",
  pm10: "col-span-3 @3xl:col-span-2",
  tvoc: "col-span-3 @3xl:col-span-2",
  illuminance: "col-span-6 @3xl:col-span-3",
};

function Reading({ metric, values, i }: { metric: Metric; values: number[]; i: number }) {
  const value = useStore((s) => s.state.sensors?.[metric]);
  const info = METRICS[metric];
  const zone = zoneOf(metric, value);
  const color = levelColor(zone?.level ?? "none");
  const first = metric === "co2";
  return (
    <Link
      href={`/history/?m=${metric}`}
      className={cx(
        "group relative flex min-w-0 rise flex-col border-b border-line py-4 pr-4 @5xl:pr-9",
        SPAN[metric] ?? "col-span-3",
      )}
      style={{ "--i": i + 3 } as React.CSSProperties}
      aria-label={`${info.name}: ${num(value, info.digits)} ${info.unit}${zone ? `, ${zone.name}` : ""}. Открыть график`}
    >
      <span className="truncate text-[14px] text-soft">{info.name}</span>
      <span className="mt-1.5 flex items-end gap-2">
        <Ticker
          text={num(value, info.digits)}
          className={cx("num font-light", first ? "text-[clamp(96px,15cqi,136px)]" : "text-[56px]")}
        />
        <span className={cx("text-[13px] whitespace-nowrap text-muted", first ? "mb-3" : "mb-1.5")}>{info.unit}</span>
        <Spark
          values={values}
          color={color}
          className={cx("ml-auto min-w-0", first ? "mb-3 h-16 flex-1 pl-4" : "mb-2 h-7 w-14 opacity-75")}
        />
      </span>
      <span className="mt-3 flex items-center gap-2.5">
        <span
          className="lamp w-7 shrink-0 origin-left transition-transform duration-500 ease-spring group-hover:scale-x-125"
          style={{ "--lamp": color } as React.CSSProperties}
        />
        <span className="flex-1 truncate text-[13.5px] text-soft">
          {zone?.name ?? (value === null || value === undefined ? "Нет данных" : "")}
        </span>
      </span>
    </Link>
  );
}

/** What the device is going to do by itself in the coming day. */
function Next() {
  const now = useNow(10_000);
  const { timezone } = useDoc("system");
  const alarms = useDoc("alarms");
  const { night } = useDoc("screen");
  const { quiet, on } = useDoc("ventilation");
  const dust = parseRange(useDoc("config").particulate.night);
  const wall = wallClock(now, timezone);
  const minute = wall.hour * 60 + wall.minute;
  const until = (t: string) => ((parseTime(t) ?? 0) - minute + DAY) % DAY || DAY;
  const list = [
    ...alarms
      .filter((a) => a.onoff)
      .map((a) => ({ in: minutesUntil(a, wall), icon: <AlarmClock />, text: "Прозвенит будильник", href: "/alarms/" })),
    ...(night.on
      ? [
          { in: until(night.from), icon: <MoonStar />, text: "Экран погаснет на ночь", href: "/screen/" },
          { in: until(night.to), icon: <Sunrise />, text: "Экран проснётся", href: "/screen/" },
        ]
      : []),
    ...(on ? [{ in: until(quiet.from), icon: <Wind />, text: "Замолчит тревога по CO₂", href: "/sound/" }] : []),
    ...(dust
      ? [
          { in: until(dust.from), icon: <Fan />, text: "Датчик пыли уснёт", href: "/device/" },
          { in: until(dust.to), icon: <Fan />, text: "Датчик пыли проснётся", href: "/device/" },
        ]
      : []),
  ]
    .filter((x) => x.in <= DAY)
    .sort((a, b) => a.in - b.in)
    .slice(0, 5);
  if (!list.length || !now) return null;
  return (
    <section className="mt-10 rise" style={{ "--i": 9 } as React.CSSProperties}>
      <h2 className="mb-2 text-[19px] font-medium">Дальше по плану</h2>
      <ol>
        {list.map((x) => (
          <li key={`${x.text}${x.in}`}>
            <Link href={x.href} className="group flex min-h-13 items-center gap-4 rounded-xl px-1 hover:bg-panel">
              <span className="w-13 num text-[24px] tabular">{formatTime(minute + x.in)}</span>
              <span className="text-muted [&_svg]:size-[18px]">{x.icon}</span>
              <span className="min-w-0 flex-1">{x.text}</span>
              <span className="text-[13.5px] whitespace-nowrap text-muted">через {duration(x.in)}</span>
            </Link>
          </li>
        ))}
      </ol>
    </section>
  );
}
