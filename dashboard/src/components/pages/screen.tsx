"use client";

import { MonitorOff, MonitorUp, MoonStar, Sun, SunMoon } from "lucide-react";
import { useState } from "react";

import { IDLE_CHOICES } from "@/lib/docs";
import { useNow } from "@/lib/hooks";
import { editDoc, useDoc, useSensors, useStore } from "@/lib/store";
import { inRange, wallClock } from "@/lib/time";

import { Twin } from "../twin/twin";
import { OpButton } from "../ui/button";
import { Segmented, Slider, Switch } from "../ui/controls";
import { Dial } from "../ui/dial";
import { Group, PageTitle, Row } from "../ui/layout";

const percent = (level: number) => `${Math.round((level / 1000) * 100)} %`;

export function ScreenPage() {
  const doc = useDoc("screen");
  const real = useStore((s) => s.state.screen);
  const lux = useSensors()?.illuminance;
  const { timezone } = useDoc("system");
  const wall = wallClock(useNow(10_000), timezone);
  const minute = wall.hour * 60 + wall.minute;
  const [dragged, setDragged] = useState<number | null>(null);
  const on = real?.on !== false;
  const level = dragged ?? (doc.auto ? real?.level : doc.level);
  const set = (x: Partial<typeof doc>) => editDoc("screen", (d) => ({ ...d, ...x }));
  const idle = (key: "idle" | "idle_charging", title: string) => (
    <Row title={title} note={doc[key] ? `Через ${doc[key]} мин` : "Не гаснет"} stack>
      <Segmented
        small
        even
        label={title}
        value={doc[key]}
        onChange={(v) => set({ [key]: v })}
        options={IDLE_CHOICES.map((m) => ({ value: m, name: m || "∞", label: m ? `${m} мин` : "Никогда" }))}
        className="w-full max-w-[460px]"
      />
    </Row>
  );
  return (
    <>
      <PageTitle docs={["screen"]}>Экран</PageTitle>
      <div className="grid gap-x-14 gap-y-9 @xl:grid-cols-[minmax(0,4fr)_minmax(0,5fr)] @5xl:grid-cols-[minmax(0,400px)_minmax(0,1fr)]">
        <div className="mx-auto w-full max-w-[300px] @xl:sticky @xl:top-8 @xl:max-w-[400px] @xl:self-start">
          <Twin {...(level === undefined ? {} : { level })} />
          <div className="mt-6 flex justify-center">
            <OpButton op="screen" args={{ on: !on }}>
              {on ? <MonitorOff className="size-[18px]" /> : <MonitorUp className="size-[18px]" />}
              {on ? "Погасить" : "Включить"}
            </OpButton>
          </div>
        </div>
        <div className="grid min-w-0 content-start gap-x-14 gap-y-9 @6xl:grid-cols-2">
          <div className="space-y-9">
            <Group title="Яркость" i={1}>
              <div className="pb-4">
                <Slider
                  tall
                  icon={<Sun className="size-6" />}
                  label="Яркость"
                  value={dragged ?? doc.level}
                  min={20}
                  max={1000}
                  step={10}
                  text={percent}
                  onChange={setDragged}
                  onCommit={(v) => {
                    setDragged(null);
                    set({ level: v, auto: false });
                  }}
                />
                <p className="mt-2.5 flex justify-between text-[14px] text-muted">
                  <span>{doc.auto ? "Сейчас выбирает сама комната" : "Постоянная"}</span>
                  <span className="text-fg tabular">{percent(level ?? doc.level)}</span>
                </p>
              </div>
              <Row
                icon={<SunMoon className="size-5" />}
                title="Подстраивать под свет"
                note={lux === null || lux === undefined ? "По датчику освещённости" : `В комнате ${lux} лк`}
              >
                <Switch label="Подстраивать под свет" checked={doc.auto} onChange={(auto) => set({ auto })} />
              </Row>
            </Group>
            <Group title="Гаснет без касаний" note="Через сколько минут; ∞ — никогда." i={2}>
              {idle("idle", "От батареи")}
              {idle("idle_charging", "На зарядке")}
            </Group>
          </div>
          <Group title="Ночь" i={3}>
            <Row
              icon={<MoonStar className="size-5" />}
              title="Гасить экран на ночь"
              note={doc.night.on ? `С ${doc.night.from} до ${doc.night.to}` : "Сейчас экран на ночь не гаснет"}
            >
              <Switch
                label="Гасить экран на ночь"
                checked={doc.night.on}
                onChange={(v) => set({ night: { ...doc.night, on: v } })}
              />
            </Row>
            <div className="pt-6">
              <Dial
                label="Ночь экрана"
                value={doc.night}
                now={minute}
                disabled={!doc.night.on}
                onChange={(r) => set({ night: { ...doc.night, ...r } })}
              />
              <p className="mt-5 text-center text-[14px] text-muted">
                {!doc.night.on
                  ? "Включите, чтобы выбрать часы."
                  : inRange(doc.night, minute)
                    ? "Сейчас ночь. Кнопка на корпусе включит экран и сейчас."
                    : "Утром загорится сам, а будильник разбудит экран раньше."}
              </p>
            </div>
          </Group>
        </div>
      </div>
    </>
  );
}
