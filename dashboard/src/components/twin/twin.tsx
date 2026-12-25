"use client";

import {
  BatteryCharging,
  BatteryMedium,
  CircleAlert,
  CircleCheck,
  Download,
  MessageCircle,
  Wifi,
  WifiOff,
  Wind,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { memo, useState } from "react";

import { airLevel, levelColor, type Metric, METRICS, zoneOf } from "@/lib/air";
import type { UiDoc } from "@/lib/docs";
import { num, WEEKDAYS } from "@/lib/format";
import { useNow, useVisible } from "@/lib/hooks";
import { type Update, updateBusy } from "@/lib/state";
import { useDoc, useStore } from "@/lib/store";
import { minutesUntil, wallClock } from "@/lib/time";

import { cx } from "../ui/cx";
import { Ticker } from "../ui/ticker";
import { Fireworks } from "./fireworks";

// The screen is 720×720; u() turns its pixels into shares of the twin's width.
export const u = (px: number) => `${(px / 7.2).toFixed(3)}cqw`;

export interface Island {
  kind: "message" | "update" | "alarm" | "music" | "co2";
  title: string;
  text?: string;
  color: string;
  progress?: number;
  icon: React.ReactNode;
}

export function updateIsland(update: Update): Island {
  const text = {
    downloading: "Скачивается",
    installing: "Устанавливается",
    restarting: "Перезапуск",
    done: "Обновлено",
    failed: "Не обновилось",
  }[update.state];
  return {
    kind: "update",
    title: text,
    text: update.version,
    color: update.state === "failed" ? "#ff453a" : update.state === "done" ? "#32d74b" : "#2d9bff",
    ...(updateBusy(update) ? { progress: update.progress } : {}),
    icon: update.state === "failed" ? <CircleAlert /> : update.state === "done" ? <CircleCheck /> : <Download />,
  };
}

function useIsland(ui: UiDoc): Island | null {
  const now = useNow();
  const message = useStore((s) => s.message);
  const update = useStore((s) => s.state.update);
  const co2 = useStore((s) => s.state.sensors?.co2) ?? 0;
  const limit = useDoc("ventilation").limit;
  if (message && message.until > now)
    return { kind: "message", title: message.text, color: "#5fdcff", icon: <MessageCircle /> };
  if (update && ui.island.update && (updateBusy(update) || now / 1000 - update.at < 600)) return updateIsland(update);
  if (co2 >= limit && ui.island.co2)
    return { kind: "co2", title: `${num(co2)} ppm`, text: "Откройте окно", color: "#ffc22d", icon: <Wind /> };
  return null;
}

export interface TwinProps {
  /** Shown in place of what really goes on, for previews. */
  island?: Island | null;
  expanded?: boolean;
  level?: number;
  on?: boolean;
  className?: string;
  /** Morphs from page to page. */
  shared?: boolean;
  children?: React.ReactNode;
}

/** The device as it is now: its clock, readings, island and light. */
export function Twin({ island, expanded, level, on, className, shared = true, children }: TwinProps) {
  const ui = useDoc("ui");
  const real = useIsland(ui);
  const screen = useStore((s) => s.state.screen);
  const online = useStore((s) => s.device.online);
  const ready = useStore((s) => s.ready);
  const sensors = useStore((s) => s.state.sensors);
  const air = airLevel(sensors);
  const [ref, visible] = useVisible<HTMLDivElement>();
  const lit = ready && (on ?? (online && screen?.on !== false));
  const light = Math.min(1, Math.max(0, ((level ?? screen?.level ?? 500) - 20) / 980));
  // The eye sees half the light as much more than half.
  const seen = Math.sqrt(light);
  return (
    <motion.div
      {...(shared ? { layoutId: "twin" } : {})}
      ref={ref}
      className={cx("relative aspect-square w-full", className)}
      role="img"
      data-theme="dark"
      aria-label={lit ? "Экран устройства включён" : "Экран устройства выключен"}
    >
      <div
        aria-hidden
        className="absolute -inset-[16%] rounded-full transition-[opacity,background-color] duration-1000"
        style={{
          background: `radial-gradient(closest-side, ${levelColor(air.level)}, transparent)`,
          opacity: lit ? `calc(var(--glow) * ${0.25 + seen * 0.55})` : 0,
        }}
      />
      <div
        aria-hidden
        className="absolute inset-0 overflow-hidden rounded-[11%] bg-black p-[3.2%] shadow-[inset_0_0_0_1px_rgb(255_255_255/0.16),inset_0_2px_3px_rgb(255_255_255/0.22),0_24px_60px_rgb(0_0_0/0.45)]"
      >
        <div className="@container relative size-full overflow-hidden rounded-[8.5%] bg-[#0a0a0b] text-white">
          <div className="absolute inset-0 transition-opacity duration-700" style={{ opacity: lit ? 1 : 0 }}>
            {children ?? <Home visible={visible && lit} />}
            <div
              className="absolute inset-0 bg-black transition-opacity duration-500"
              style={{ opacity: (1 - seen) * 0.72 }}
            />
            <Fireworks />
            <IslandPill island={lit ? (island === undefined ? real : island) : null} expanded={expanded} />
          </div>
          {/* Light lying on the glass. */}
          <div
            className="absolute inset-0 bg-[linear-gradient(128deg,rgb(255_255_255/0.1),transparent_34%)]"
            style={{ opacity: lit ? 0.35 : 1 }}
          />
        </div>
      </div>
    </motion.div>
  );
}

const READINGS: Metric[] = ["pm25", "pm10", "noise", "tvoc", "co2", "temperature", "humidity"];

function Home({ visible }: { visible: boolean }) {
  const ui = useDoc("ui");
  const { timezone } = useDoc("system");
  const alarms = useDoc("alarms");
  const now = useNow();
  const sensors = useStore((s) => s.state.sensors);
  const wifi = useStore((s) => s.state.wifi);
  const wall = wallClock(now, timezone);
  const air = airLevel(sensors);
  const hour = ui.clock24 ? wall.hour : wall.hour % 12 || 12;
  const next = alarms.filter((a) => a.onoff).sort((a, b) => minutesUntil(a, wall) - minutesUntil(b, wall))[0];
  const Battery = sensors?.charging ? BatteryCharging : BatteryMedium;
  const Signal = wifi?.state === "COMPLETED" || !wifi ? Wifi : WifiOff;
  const two = (n: number) => String(n).padStart(2, "0");
  return (
    <div className="absolute inset-0 bg-[#1a1a1b]">
      <Plate x={30} y={30} w={145} h={145}>
        <div
          className="flex size-full flex-col items-center justify-evenly text-[#c9c9cb]"
          style={{ fontSize: u(28), paddingBlock: u(12) }}
        >
          <Signal style={{ width: u(44), height: u(44) }} strokeWidth={2} />
          <span className="flex items-center" style={{ gap: u(6) }}>
            <Battery style={{ width: u(36), height: u(36) }} strokeWidth={1.8} />
            {ui.battery_percentage && (
              <span className="num" style={{ fontSize: u(36) }}>
                {num(sensors?.battery)}
              </span>
            )}
          </span>
        </div>
      </Plate>
      <Top x={185} name="Воздух" color={levelColor(air.level)}>
        {{ good: "Свежий", fair: "Средний", poor: "Плохой", bad: "Опасный", cold: "—", none: "—" }[air.level]}
      </Top>
      <Top x={360} name="Будильник" color={next ? "#00e0ff" : "#3a3a3d"}>
        {next?.displayTime ?? "Нет"}
      </Top>
      <Plate x={545} y={30} w={145} h={145}>
        <div className="flex size-full flex-col items-center justify-around" style={{ paddingBlock: u(6) }}>
          <span className="text-[#b5b5b8]" style={{ fontSize: u(32) }}>
            {WEEKDAYS[wall.weekday - 1]}
          </span>
          <span className="num font-semibold" style={{ fontSize: u(54), lineHeight: 1 }}>
            {two(wall.day)}
          </span>
        </div>
      </Plate>
      <Flap x={30} value={ui.clock24 ? two(hour) : String(hour)} live={visible} />
      <Flap x={370} value={two(wall.minute)} live={visible} />
      <div className="absolute flex" style={{ left: u(30), right: u(30), top: u(562) }}>
        {READINGS.map((m) => {
          const color = levelColor(zoneOf(m, sensors?.[m])?.level ?? "none");
          return (
            <div key={m} className="flex w-0 flex-1 flex-col items-center">
              <span className="whitespace-nowrap text-[#96969a]" style={{ fontSize: u(17), lineHeight: u(24) }}>
                {METRICS[m].short}
              </span>
              <span style={{ fontSize: u(40), lineHeight: u(46) }}>
                <Ticker className="num font-semibold" text={num(sensors?.[m], m === "temperature" ? 1 : 0)} />
              </span>
              <Lamp color={color} w={62} />
            </div>
          );
        })}
      </div>
    </div>
  );
}

function Top({ x, name, color, children }: { x: number; name: string; color: string; children: React.ReactNode }) {
  return (
    <div className="absolute flex flex-col items-center" style={{ left: u(x), top: u(46), width: u(175) }}>
      <span className="text-[#96969a]" style={{ fontSize: u(23), lineHeight: u(32) }}>
        {name}
      </span>
      <span className="num font-semibold" style={{ fontSize: u(44), lineHeight: u(54) }}>
        {children}
      </span>
      <Lamp color={color} w={76} />
    </div>
  );
}

function Lamp({ color, w }: { color: string; w: number }) {
  return (
    <span
      className="rounded-full bg-black transition-shadow duration-700"
      style={{
        width: u(w),
        height: u(13),
        padding: u(3),
        marginTop: u(12),
        boxShadow: `0 0 ${u(14)} color-mix(in oklab, ${color} 45%, transparent)`,
      }}
    >
      <span className="block size-full rounded-full transition-colors duration-700" style={{ background: color }} />
    </span>
  );
}

function Plate({ x, y, w, h, children }: { x: number; y: number; w: number; h: number; children: React.ReactNode }) {
  return (
    <div
      className="absolute overflow-hidden bg-[#222224]"
      style={{
        left: u(x),
        top: u(y),
        width: u(w),
        height: u(h),
        borderRadius: u(24),
        boxShadow: `0 0 0 ${u(4)} #000, inset 0 ${u(2)} 0 #4b4b4e`,
      }}
    >
      {children}
      <span className="absolute inset-x-0 top-1/2 bg-black/70" style={{ height: u(2) }} />
    </div>
  );
}

/** Two digits on a split flap: the old upper half falls over the new lower one. */
export const Flap = memo(function Flap({ x, value, live }: { x: number; value: string; live: boolean }) {
  const [pair, setPair] = useState({ now: value, was: value });
  if (pair.now !== value) setPair({ now: value, was: pair.now });
  const { now, was } = pair;
  const half = (text: string, top: boolean, extra?: React.CSSProperties, key?: string) => (
    <div
      key={key}
      className={cx(
        "absolute inset-x-0 h-1/2 overflow-hidden backface-hidden",
        top ? "top-0 origin-bottom" : "bottom-0 origin-top",
      )}
      style={{
        background: top ? "#1d1d1f" : "#262628",
        borderRadius: top ? `${u(24)} ${u(24)} 0 0` : `0 0 ${u(24)} ${u(24)}`,
        boxShadow: top ? `inset 0 ${u(2)} 0 #48484b` : undefined,
        ...extra,
      }}
    >
      <span
        className={cx(
          "absolute inset-x-0 grid h-[200%] place-items-center num font-semibold tabular",
          top ? "top-0" : "bottom-0",
        )}
        style={{ fontSize: u(292), lineHeight: 1, color: top ? "#b4b4b6" : "#fff" }}
      >
        <span style={{ transform: `translateY(${u(4)})` }}>{text}</span>
      </span>
    </div>
  );
  const falls = live && was !== now;
  return (
    <div
      className="absolute"
      style={{
        left: u(x),
        top: u(206),
        width: u(320),
        height: u(308),
        borderRadius: u(24),
        boxShadow: `0 0 0 ${u(4)} #000`,
        perspective: u(1400),
      }}
    >
      {half(now, true)}
      {half(falls ? was : now, false)}
      {falls && half(was, true, { animation: "flap-down 0.28s ease-in forwards" }, `a${now}`)}
      {falls && half(now, false, { animation: "flap-up 0.34s 0.28s cubic-bezier(0.3, 1.5, 0.5, 1) both" }, `b${now}`)}
      <span className="absolute inset-x-0 top-1/2 -translate-y-1/2 bg-black" style={{ height: u(4) }} />
      {[0, 1].map((side) => (
        <span
          key={side}
          className="absolute top-1/2 -translate-y-1/2 border-black bg-[#2b2b2d]"
          style={{ [side ? "right" : "left"]: u(-4), width: u(10), height: u(40), borderWidth: u(2) }}
        />
      ))}
    </div>
  );
});

export function IslandPill({ island, expanded }: { island: Island | null; expanded?: boolean | undefined }) {
  // What is new stays open; the rest is a pill.
  const open = expanded ?? (island?.kind === "message" || island?.progress !== undefined);
  return (
    <AnimatePresence>
      {island && (
        <motion.div
          key="island"
          initial={{ opacity: 0, scale: 0.3, y: "-40%" }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          exit={{ opacity: 0, scale: 0.3, y: "-40%" }}
          transition={{ type: "spring", stiffness: 260, damping: 20 }}
          className="absolute inset-x-0 z-10 flex justify-center"
          style={{ top: u(12) }}
        >
          <motion.div
            layout
            transition={{ type: "spring", stiffness: 280, damping: 22 }}
            className="relative overflow-hidden bg-black"
            style={{
              borderRadius: 24,
              boxShadow: `inset 0 0 0 1px rgb(255 255 255 / 0.16), 0 0 ${u(50)} rgb(0 0 0 / 0.8)`,
              width: open ? u(580) : undefined,
            }}
          >
            <motion.div
              layout="position"
              key={`${island.kind}${open}`}
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              className="flex items-center"
              style={{ padding: open ? `${u(22)} ${u(28)}` : `${u(9)} ${u(20)}`, gap: u(open ? 22 : 12) }}
            >
              <span
                className="shrink-0 [&_svg]:size-full"
                style={{ color: island.color, width: u(open ? 56 : 30), height: u(open ? 56 : 30) }}
              >
                {island.icon}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate font-medium" style={{ fontSize: u(open ? 30 : 24), lineHeight: 1.25 }}>
                  {island.title}
                </span>
                {open && island.text && (
                  <span className="block truncate text-white/60" style={{ fontSize: u(23) }}>
                    {island.text}
                  </span>
                )}
                {open && island.progress !== undefined && (
                  <span
                    className="block overflow-hidden rounded-full bg-white/20"
                    style={{ height: u(8), marginTop: u(10) }}
                  >
                    <span
                      className="block h-full origin-left rounded-full transition-transform duration-500"
                      style={{ background: island.color, transform: `scaleX(${island.progress / 100})` }}
                    />
                  </span>
                )}
              </span>
              {island.kind === "music" && <Equalizer />}
            </motion.div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

export function Equalizer({ color = "#1ed760" }: { color?: string }) {
  return (
    <span className="flex shrink-0 items-center" style={{ gap: u(4), height: u(28) }}>
      {[0, 1, 2, 3].map((i) => (
        <span
          key={i}
          className="h-full rounded-full"
          style={{
            width: u(5),
            background: color,
            animation: `equalizer ${0.42 + i * 0.11}s ${i * -0.2}s ease-in-out infinite alternate`,
          }}
        />
      ))}
    </span>
  );
}
