"use client";

import { Square, Volume2 } from "lucide-react";
import { useState } from "react";

import { levelColor, METRICS } from "@/lib/air";
import { num } from "@/lib/format";
import { useNow } from "@/lib/hooks";
import { editDoc, toggleSound, useDoc, useOnline, useSensors, useStore } from "@/lib/store";
import { wallClock } from "@/lib/time";

import { Button } from "../ui/button";
import { Slider, Stepper, Switch } from "../ui/controls";
import { cx } from "../ui/cx";
import { Dial } from "../ui/dial";
import { Group, PageTitle, Panel, Row } from "../ui/layout";

export function SoundPage() {
  const sound = useDoc("sound");
  const air = useDoc("ventilation");
  const { timezone } = useDoc("system");
  const wall = wallClock(useNow(10_000), timezone);
  const set = (x: Partial<typeof sound>) => editDoc("sound", (d) => ({ ...d, ...x }));
  const setAir = (x: Partial<typeof air>) => editDoc("ventilation", (d) => ({ ...d, ...x }));
  return (
    <>
      <PageTitle docs={["sound", "ventilation"]}>Звук и воздух</PageTitle>
      <div className="grid gap-x-9 gap-y-10 @xl:grid-cols-2 @5xl:gap-x-16">
        <div className="min-w-0 space-y-9">
          <Group title="Громкость" i={1}>
            <Volume id="alarm" title="Будильник" value={sound.alarm} onChange={(alarm) => set({ alarm })} />
            <Volume id="alert" title="Тревога" value={sound.alert} onChange={(alert) => set({ alert })} />
            <Volume id="voice" title="Голос" value={sound.voice} onChange={(voice) => set({ voice })} />
            {sound.voice > 0 && (
              <Volume title="Голос в тихие часы" value={sound.voice_night} onChange={(v) => set({ voice_night: v })} />
            )}
          </Group>
          <Group title="Как звонит будильник" i={2}>
            <Row title="«Позже» откладывает">
              <Stepper
                label="Позже откладывает"
                value={sound.snooze_minutes}
                min={1}
                max={60}
                onChange={(v) => set({ snooze_minutes: v })}
                text={(v) => `${v} мин`}
              />
            </Row>
            <Row title="Громкость нарастает" note={sound.swell_seconds ? undefined : "Сразу на полную"}>
              <Stepper
                label="Громкость нарастает"
                value={sound.swell_seconds}
                min={0}
                max={120}
                step={5}
                onChange={(v) => set({ swell_seconds: v })}
                text={(v) => `${v} с`}
              />
            </Row>
            <Swell seconds={sound.swell_seconds} volume={sound.alarm} />
          </Group>
        </div>
        <div className="min-w-0">
          <Group
            title="«Откройте окно»"
            i={3}
            note="Когда CO₂ поднимается выше порога, устройство звучит и показывает карточку."
            aside={<Switch label="Тревога по CO₂" checked={air.on} onChange={(on) => setAir({ on })} />}
          >
            <div className={cx("pb-6 transition-opacity duration-300", !air.on && "opacity-45")}>
              <Gauge limit={air.limit} rearm={air.rearm} onChange={setAir} />
            </div>
            <Row title="Напоминать каждые" note={`Пока CO₂ не опустится ниже ${num(air.rearm)} ppm`}>
              <Stepper
                label="Напоминать каждые"
                value={air.repeat_minutes}
                min={5}
                max={240}
                step={5}
                onChange={(v) => setAir({ repeat_minutes: v })}
                text={(v) => `${v} мин`}
              />
            </Row>
            <div className="pt-5">
              <p>Тихие часы</p>
              <p className="mt-0.5 mb-5 text-[13.5px] text-muted">В это время тревога молчит, а голос тише.</p>
              <Dial
                label="Тихие часы"
                value={air.quiet}
                now={wall.hour * 60 + wall.minute}
                disabled={!air.on && !sound.voice}
                onChange={(quiet) => setAir({ quiet })}
              />
            </div>
          </Group>
        </div>
      </div>
    </>
  );
}

function Volume({
  id,
  title,
  value,
  onChange,
}: {
  /** What "Проверить" plays; without it there is no button. */
  id?: "alarm" | "alert" | "voice";
  title: string;
  value: number;
  onChange: (v: number) => void;
}) {
  const playing = useStore((s) => id !== undefined && s.sound === id);
  const online = useOnline();
  return (
    <div className="py-4">
      <div className="mb-1 flex items-center gap-3">
        <span className="flex-1">{title}</span>
        <span className="num text-[26px] tabular">{value} %</span>
        {id && (
          <Button
            size="s"
            aria-disabled={!online || undefined}
            onClick={() => void toggleSound(id, { kind: id })}
            className="min-w-32"
          >
            {playing ? (
              <>
                <Square className="size-3.5" /> Стоп
              </>
            ) : (
              <>
                <Volume2 className="size-4" /> Проверить
              </>
            )}
          </Button>
        )}
      </div>
      <Slider
        label={`Громкость: ${title.toLowerCase()}`}
        value={value}
        min={0}
        max={100}
        step={5}
        largeStep={20}
        text={(v) => `${v} %`}
        onChange={onChange}
      />
    </div>
  );
}

/** How loud the alarm is second by second. */
function Swell({ seconds, volume }: { seconds: number; volume: number }) {
  const total = 48;
  return (
    <div
      className="flex h-20 items-end gap-[3px] pt-4"
      role="img"
      aria-label={seconds ? `Громкость растёт ${seconds} секунд` : "Сразу полная громкость"}
    >
      {Array.from({ length: total }, (_, i) => {
        const t = (i / total) * 130;
        const v = seconds ? Math.min(1, 0.5 + t / seconds / 2) : 1;
        return (
          <span
            key={i}
            className="h-full flex-1 origin-bottom rounded-[3px] bg-ice transition-transform duration-500 ease-spring"
            style={{
              transform: `scaleY(${Math.max(0.03, v * (volume / 100))})`,
              opacity: v < 1 ? 0.5 : 1,
              transitionDelay: `${i * 4}ms`,
            }}
          />
        );
      })}
    </div>
  );
}

const [MIN, MAX] = [400, 2400];
const at = (ppm: number) => ((Math.min(MAX, Math.max(MIN, ppm)) - MIN) / (MAX - MIN)) * 100;

/** The CO2 scale with the room on it now, the alert's limit and where it is armed again. */
function Gauge({
  limit,
  rearm,
  onChange,
}: {
  limit: number;
  rearm: number;
  onChange: (x: { limit?: number; rearm?: number }) => void;
}) {
  const co2 = useSensors()?.co2;
  const [drag, setDrag] = useState<{ limit: number; rearm: number } | null>(null);
  const shown = drag ?? { limit, rearm };
  const zones = METRICS.co2.zones;
  return (
    <Panel className="px-5 pt-5 pb-3">
      <div className="flex items-end justify-between">
        <div>
          <p className="text-[13px] text-muted">Сейчас</p>
          <p className="num text-[52px] leading-none font-light">{num(co2)}</p>
        </div>
        <div className="text-right">
          <p className="text-[13px] text-muted">Тревога от</p>
          <p className="num text-[52px] leading-none font-light">{num(shown.limit)}</p>
        </div>
      </div>
      <div className="relative mx-3 mt-7 mb-2 h-3" aria-hidden>
        <div className="absolute inset-0 flex gap-0.5 overflow-hidden rounded-full">
          {zones.map((z, i) => (
            <span
              key={z.name}
              style={{ width: `${at(z.to) - at(zones[i - 1]?.to ?? MIN)}%`, background: levelColor(z.level) }}
            />
          ))}
        </div>
        {co2 !== null && co2 !== undefined && (
          <span
            className="absolute inset-0 transition-transform duration-1000 ease-glide"
            style={{ transform: `translateX(${at(co2)}%)` }}
          >
            <span className="absolute -top-2 -left-[3px] h-7 w-1.5 rounded-full bg-fg shadow-[0_0_0_3px_var(--bg)]" />
          </span>
        )}
      </div>
      <Slider
        label="Порог тревоги"
        value={shown.limit}
        min={MIN}
        max={MAX}
        step={50}
        largeStep={200}
        text={(v) => `${v} ppm`}
        onChange={(v) => {
          const next = Math.max(MIN + 50, v);
          setDrag({ limit: next, rearm: Math.min(shown.rearm, next - 50) });
        }}
        onCommit={() => {
          if (drag) onChange(drag);
          setDrag(null);
        }}
      />
      <p className="mt-3 flex justify-between text-[14px]">
        <span className="text-soft">Снова готова ниже</span>
        <span className="tabular">{num(shown.rearm)} ppm</span>
      </p>
      <Slider
        label="Тревога снова готова ниже"
        value={shown.rearm}
        min={MIN}
        max={MAX}
        step={50}
        largeStep={200}
        text={(v) => `${v} ppm`}
        color="var(--good)"
        onChange={(v) => {
          const next = Math.min(MAX - 50, v);
          setDrag({ limit: Math.max(shown.limit, next + 50), rearm: next });
        }}
        onCommit={() => {
          if (drag) onChange(drag);
          setDrag(null);
        }}
      />
    </Panel>
  );
}
