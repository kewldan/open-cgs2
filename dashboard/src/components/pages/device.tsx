"use client";

import { ArrowRight, Cpu, Power, RefreshCw, RotateCcw, SquareTerminal } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import Link from "next/link";
import { useMemo, useState } from "react";

import { defaults, UPDATE_FROM } from "@/lib/docs";
import { ago, bytes, duration, num } from "@/lib/format";
import { useNow } from "@/lib/hooks";
import { updateBusy } from "@/lib/state";
import { editDoc, editWithUndo, run, useDoc, useSensors, useStore } from "@/lib/store";
import { formatRange, parseRange, wallClock } from "@/lib/time";

import { Button, OpButton } from "../ui/button";
import { Select, Stepper, Switch } from "../ui/controls";
import { Dial } from "../ui/dial";
import { TextField } from "../ui/field";
import { Group, PageTitle, Panel, Row } from "../ui/layout";
import { HoldButton } from "../ui/overlay";
import { Ticker } from "../ui/ticker";

export function DevicePage() {
  return (
    <>
      <PageTitle docs={["config", "calibration", "system"]}>Устройство</PageTitle>
      <div className="grid items-start gap-x-9 gap-y-10 @xl:grid-cols-2 @5xl:gap-x-16 @7xl:grid-cols-3">
        <div className="min-w-0 space-y-10">
          <Software />
          <Identity />
        </div>
        <div className="min-w-0 space-y-10">
          <Calibration />
          <Time />
        </div>
        <div className="grid min-w-0 gap-x-9 gap-y-10 @xl:col-span-2 @xl:grid-cols-2 @5xl:gap-x-16 @7xl:col-span-1 @7xl:grid-cols-1">
          <Particulate />
          <div className="space-y-10">
            <Health />
            <Danger />
          </div>
        </div>
      </div>
    </>
  );
}

const STATES = {
  downloading: "Скачивается",
  installing: "Устанавливается",
  restarting: "Перезапускается",
  done: "Обновлено",
  failed: "Не обновилось",
};

function Software() {
  const doc = useDoc("system");
  const update = useStore((s) => s.state.update);
  const version = useStore((s) => s.state.system?.version);
  const now = useNow(10_000);
  const set = (x: Partial<typeof doc>) => editDoc("system", (d) => ({ ...d, ...x }));
  const busy = updateBusy(update);
  return (
    <section>
      <Panel className="mb-3 p-6" i={1}>
        <div className="flex items-start gap-4">
          <div className="min-w-0 flex-1">
            <p className="text-[13px] text-muted">Прошивка</p>
            <p className="num text-[64px] leading-none font-light">{version ?? "—"}</p>
          </div>
          <OpButton op="update_check" args={{}} done="Проверяем обновления" disabled={busy}>
            <RefreshCw className="size-4" /> Проверить
          </OpButton>
        </div>
        <AnimatePresence initial={false}>
          {update && (
            <motion.div
              key={busy ? "busy" : update.state}
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              className="overflow-hidden"
              role="status"
            >
              <div className="pt-5">
                <p className="flex items-center gap-2">
                  <span className={update.state === "failed" ? "text-danger" : ""}>{STATES[update.state]}</span>
                  <span className="flex items-center gap-1.5 text-muted">
                    {update.from} <ArrowRight className="size-3.5" aria-label="на" /> {update.version}
                  </span>
                  {busy ? (
                    <Ticker text={`${update.progress ?? 0} %`} className="ml-auto num text-[24px]" />
                  ) : (
                    <span className="ml-auto text-[13px] text-muted">{ago(update.at * 1000, now)}</span>
                  )}
                </p>
                {busy && (
                  <div
                    className="mt-3 h-2 overflow-hidden rounded-full bg-panel-3"
                    role="progressbar"
                    aria-label="Обновление"
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={update.progress ?? 0}
                  >
                    <div
                      className="h-full origin-left rounded-full bg-ice transition-transform duration-500 ease-glide"
                      style={{ transform: `scaleX(${(update.progress ?? 0) / 100})` }}
                    />
                  </div>
                )}
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </Panel>
      <Group i={1}>
        <Row title="Обновляться автоматически">
          <Switch
            label="Обновляться автоматически"
            checked={doc.updates.on}
            onChange={(on) => set({ updates: { ...doc.updates, on } })}
          />
        </Row>
        <div className="py-4">
          <TextField
            label="Откуда брать обновления"
            value={doc.updates.from}
            placeholder="Официальные выпуски"
            hint="Свой источник: OWNER/REPO ТЕГ"
            onChange={(from) => set({ updates: { ...doc.updates, from: from.trim() } })}
            check={(s) => (!s.trim() || UPDATE_FROM.test(s.trim()) ? null : "Формат: OWNER/REPO ТЕГ")}
          />
        </div>
      </Group>
    </section>
  );
}

function Identity() {
  const { device } = useDoc("config");
  const set = (x: Partial<typeof device>) => editDoc("config", (d) => ({ ...d, device: { ...d.device, ...x } }));
  return (
    <Group title="Имя" note="Под ним устройство видно в Home Assistant. После правки датчики перезапустятся." i={2}>
      <div className="grid gap-4 pt-1 @5xl:grid-cols-2 @7xl:grid-cols-1">
        <TextField
          label="Название"
          value={device.name}
          onChange={(name) => set({ name })}
          check={(s) => (s.trim() ? null : "Без имени нельзя")}
        />
        <TextField label="Комната" value={device.area} placeholder="Не указана" onChange={(area) => set({ area })} />
      </div>
    </Group>
  );
}

function Calibration() {
  const doc = useDoc("calibration");
  const sensors = useSensors();
  // What the sensors would say without the corrections in force, to show what a change does before it arrives.
  const applied = useStore((s) => s.slots.calibration?.doc?.value) ?? defaults("calibration");
  const synced = useStore((s) => s.slots.calibration?.doc?.synced !== false);
  const [seen, setSeen] = useState({ applied, sensors });
  // Readings still follow the old corrections until the device has the new ones.
  if (synced && (seen.applied !== applied || seen.sensors !== sensors)) setSeen({ applied, sensors });
  const raw = {
    t: seen.sensors?.temperature != null ? seen.sensors.temperature - seen.applied.temperature_offset : null,
    h:
      seen.sensors?.humidity != null
        ? (seen.sensors.humidity - seen.applied.humidity_offset) / seen.applied.humidity_scale
        : null,
  };
  const t = raw.t === null ? null : raw.t + doc.temperature_offset;
  const h = raw.h === null ? null : Math.min(100, Math.max(0, raw.h * doc.humidity_scale + doc.humidity_offset));
  const set = (x: Partial<typeof doc>) => editDoc("calibration", (d) => ({ ...d, ...x }));
  const signed = (v: number, unit: string) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${num(Math.abs(v), 1)}${unit}`;
  const own = JSON.stringify(doc) !== JSON.stringify(defaults("calibration"));
  return (
    <Group
      title="Калибровка"
      note="Сверьте с термометром, которому доверяете. Дайте устройству прогреться хотя бы час."
      i={2}
      aside={
        own && (
          <Button
            size="s"
            look="ghost"
            onClick={() => editWithUndo("calibration", "Калибровка сброшена", () => defaults("calibration"))}
          >
            Сбросить
          </Button>
        )
      }
    >
      <Panel className="mb-2 grid grid-cols-2 divide-x divide-line py-5" i={2}>
        {(
          [
            ["Температура", raw.t, t, "°"],
            ["Влажность", raw.h, h, "%"],
          ] as const
        ).map(([name, a, b, unit]) => (
          <div key={name} className="min-w-0 px-5">
            <p className="text-[13px] text-muted">{name}</p>
            <p className="mt-1 text-[48px]">
              <Ticker text={b === null ? "—" : `${num(b, 1)}${unit}`} className="num font-light" />
            </p>
            <p className="mt-1 text-[13.5px] text-muted">без поправки {a === null ? "—" : `${num(a, 1)}${unit}`}</p>
          </div>
        ))}
      </Panel>
      <Row title="Температура">
        <Stepper
          label="Поправка температуры"
          value={doc.temperature_offset}
          min={-10}
          max={10}
          step={0.1}
          onChange={(v) => set({ temperature_offset: v })}
          text={(v) => signed(v, "°")}
        />
      </Row>
      <Row title="Влажность">
        <Stepper
          label="Поправка влажности"
          value={doc.humidity_offset}
          min={-20}
          max={20}
          step={0.5}
          onChange={(v) => set({ humidity_offset: v })}
          text={(v) => signed(v, "")}
        />
      </Row>
      <Row title="Множитель влажности" note="Обычно 0,9">
        <Stepper
          label="Множитель влажности"
          value={doc.humidity_scale}
          min={0.5}
          max={1.5}
          step={0.01}
          onChange={(v) => set({ humidity_scale: v })}
          text={(v) => `×${num(v, 2)}`}
        />
      </Row>
    </Group>
  );
}

function Time() {
  const doc = useDoc("system");
  const now = useNow();
  const set = (x: Partial<typeof doc>) => editDoc("system", (d) => ({ ...d, ...x }));
  const zones = useMemo(() => {
    const list = Intl.supportedValuesOf("timeZone");
    return (list.includes(doc.timezone) ? list : [doc.timezone, ...list]).map((z) => ({
      value: z,
      name: z.replaceAll("_", " "),
    }));
  }, [doc.timezone]);
  const w = wallClock(now, doc.timezone);
  return (
    <Group title="Время и праздники" i={3}>
      <Row
        title="Часовой пояс"
        note={now ? `Там сейчас ${String(w.hour).padStart(2, "0")}:${String(w.minute).padStart(2, "0")}` : undefined}
      >
        <Select
          filter
          label="Часовой пояс"
          value={doc.timezone}
          options={zones}
          onChange={(timezone) => set({ timezone })}
          className="max-w-[54%]"
        />
      </Row>
      <div className="py-4">
        <TextField
          label="Сервер времени"
          value={doc.ntp_server}
          placeholder="По умолчанию"
          hint="Адрес сервера NTP, если в сети есть свой"
          onChange={(v) => set({ ntp_server: v.trim() })}
          check={(s) => (/^[\w.:-]*$/.test(s.trim()) ? null : "Имя сервера или IP")}
        />
      </div>
      <Row title="Новогодний салют" note="Обратный отсчёт и фейерверк 31 декабря">
        <Switch label="Новогодний салют" checked={doc.new_year} onChange={(new_year) => set({ new_year })} />
      </Row>
      <Row title="Счётчик кадров" note="Поверх экрана, для отладки">
        <Switch label="Счётчик кадров" checked={doc.perf_overlay} onChange={(perf_overlay) => set({ perf_overlay })} />
      </Row>
    </Group>
  );
}

function Particulate() {
  const { particulate } = useDoc("config");
  const { timezone } = useDoc("system");
  const w = wallClock(useNow(10_000), timezone);
  const range = parseRange(particulate.night) ?? { from: "22:00", to: "08:30" };
  return (
    <Group title="Сон датчика пыли" note="В это время не шумит вентилятор, а PM2.5 и PM10 не измеряются." i={4}>
      <div className="pt-4">
        <Dial
          label="Сон датчика пыли"
          value={range}
          now={w.hour * 60 + w.minute}
          color="var(--soft)"
          onChange={(r) =>
            editDoc("config", (d) => ({ ...d, particulate: { ...d.particulate, night: formatRange(r) } }))
          }
        />
      </div>
    </Group>
  );
}

function Meter({ name, used, text }: { name: string; used: number; text: string }) {
  const color = used > 0.9 ? "var(--bad)" : used > 0.75 ? "var(--poor)" : "var(--fg)";
  return (
    <div className="py-3.5">
      <p className="flex justify-between gap-3">
        <span>{name}</span>
        <span className="text-soft tabular">{text}</span>
      </p>
      <div
        className="mt-2.5 h-1.5 overflow-hidden rounded-full bg-panel-2"
        role="meter"
        aria-label={name}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(used * 100)}
      >
        <div
          className="h-full origin-left rounded-full transition-transform duration-700 ease-glide"
          style={{ background: color, transform: `scaleX(${used})` }}
        />
      </div>
    </div>
  );
}

function Health() {
  const s = useStore((x) => x.state.system);
  if (!s)
    return (
      <Group title="Состояние" i={5}>
        <p className="py-4 text-muted">Устройство ещё не прислало данных о себе.</p>
      </Group>
    );
  const { memory, storage } = s;
  return (
    <Group
      title="Состояние"
      i={5}
      aside={
        <Link href="/logs/" className="flex h-11 press items-center gap-2 rounded-full px-3 text-soft hover:text-fg">
          <SquareTerminal className="size-4" /> Логи
        </Link>
      }
    >
      {memory && (
        <Meter
          name="Память"
          used={1 - memory.available / memory.total}
          text={`${bytes(memory.total - memory.available)} из ${bytes(memory.total)}`}
        />
      )}
      {storage && (
        <Meter name="Хранилище" used={1 - storage.free / storage.total} text={`свободно ${bytes(storage.free)}`} />
      )}
      <dl className="tabular">
        {(
          [
            ["Работает", s.uptime === undefined ? null : duration(s.uptime / 60)],
            [
              "Процессор",
              s.soc_temperature == null ? null : `${num(s.soc_temperature, 1)} °C, нагрузка ${num(s.load, 2)}`,
            ],
            ["Ядро", s.kernel],
            ["Заводская прошивка", s.firmware],
          ] as const
        )
          .filter(([, v]) => v)
          .map(([k, v]) => (
            <div key={k} className="flex justify-between gap-4 py-1.5">
              <dt className="text-muted">{k}</dt>
              <dd className="min-w-0 truncate">{v}</dd>
            </div>
          ))}
      </dl>
    </Group>
  );
}

function Danger() {
  return (
    <Group title="Питание" i={6}>
      <div className="grid gap-2 pt-1">
        <HoldButton
          icon={<RefreshCw className="size-5" />}
          onDone={() => void run("restart_screen", {}, "Экран перезапускается")}
        >
          Перезапустить экран
        </HoldButton>
        <HoldButton
          icon={<Cpu className="size-5" />}
          onDone={() => void run("restart_sensors", {}, "Датчики перезапускаются")}
        >
          Перезапустить датчики
        </HoldButton>
        <HoldButton
          icon={<RotateCcw className="size-5" />}
          onDone={() => void run("reboot", {}, "Устройство перезагружается")}
        >
          Перезагрузить
        </HoldButton>
        <HoldButton
          danger
          icon={<Power className="size-5" />}
          onDone={() => void run("poweroff", {}, "Устройство выключается")}
        >
          Выключить
        </HoldButton>
        <p className="mt-1 text-[13.5px] text-muted">
          Выключенное устройство отсюда не включить: понадобится кнопка на корпусе.
        </p>
      </div>
    </Group>
  );
}
