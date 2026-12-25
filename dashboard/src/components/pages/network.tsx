"use client";

import { Lock, RefreshCw, TriangleAlert, WifiOff } from "lucide-react";
import { motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";

import type { Network } from "@/lib/state";
import { run, useOnline, useStore } from "@/lib/store";

import { Button, OpButton } from "../ui/button";
import { Select } from "../ui/controls";
import { cx } from "../ui/cx";
import { inputLook } from "../ui/field";
import { Empty, Group, PageTitle } from "../ui/layout";
import { Confirm, Sheet } from "../ui/overlay";

const bars = (rssi: number | null | undefined) =>
  rssi === null || rssi === undefined ? 0 : rssi >= -55 ? 4 : rssi >= -65 ? 3 : rssi >= -75 ? 2 : 1;
const WORDS = ["Нет сигнала", "Слабый сигнал", "Средний сигнал", "Хороший сигнал", "Отличный сигнал"];

function Signal({ rssi, className }: { rssi: number | null | undefined; className?: string }) {
  const n = bars(rssi);
  return (
    <span role="img" aria-label={WORDS[n]} className={cx("flex h-5 w-6 items-end gap-[3px]", className)}>
      {[1, 2, 3, 4].map((i) => (
        <span
          key={i}
          className={cx(
            "flex-1 origin-bottom rounded-sm transition-colors duration-500",
            i <= n ? "bg-fg" : "bg-panel-3",
          )}
          style={{ height: `${i * 25}%` }}
        />
      ))}
    </span>
  );
}

const EVENTS: Record<string, (ssid: string) => [boolean, string, string?]> = {
  password: (s) => [false, `«${s}» не принял пароль`, "Устройство вернулось в прежнюю сеть."],
  timeout: (s) => [false, `«${s}» не отвечает`, "Подключиться за отведённое время не вышло."],
  failed: (s) => [false, `Не получилось подключиться к «${s}»`],
  forgot: (s) => [true, `Сеть «${s}» забыта`],
  "forget-failed": (s) => [false, `Не получилось забыть «${s}»`],
};

export function NetworkPage() {
  const wifi = useStore((s) => s.state.wifi);
  const online = useOnline();
  const [join, setJoin] = useState<Network | null>(null);
  const [forget, setForget] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  const event = wifi?.event;
  const seen = useRef(event?.n);
  useEffect(() => {
    if (!event || event.n === seen.current) return;
    // The first event known is old news.
    const fresh = seen.current !== undefined || event.n === 1;
    seen.current = event.n;
    if (!fresh) return;
    const [ok, title, description] = EVENTS[event.kind]?.(event.ssid) ?? [false, event.kind];
    (ok ? toast.success : toast.error)(title, { description });
  }, [event]);

  const connected = wifi?.state === "COMPLETED";
  const current = connected ? wifi?.ssid : null;
  const networks = (wifi?.networks ?? [])
    .filter((n) => n.ssid !== current)
    .sort((a, b) => Number(b.saved) - Number(a.saved) || b.rssi - a.rssi);
  const away = (wifi?.saved ?? []).filter((s) => s !== current && !networks.some((n) => n.ssid === s));
  const n = bars(wifi?.rssi);
  return (
    <>
      <PageTitle
        aside={
          <OpButton op="wifi_scan" args={{}}>
            <RefreshCw className="size-4" /> Искать
          </OpButton>
        }
      >
        Сеть
      </PageTitle>
      <div className="grid gap-x-9 gap-y-10 @xl:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] @5xl:gap-x-16">
        <section className="rise @xl:sticky @xl:top-10 @xl:self-start" style={{ "--i": 1 } as React.CSSProperties}>
          <div className="mb-6 flex h-24 max-w-56 items-end gap-2" aria-hidden>
            {[1, 2, 3, 4].map((i) => (
              <motion.span
                key={i}
                className={cx("flex-1 origin-bottom rounded-2xl", connected && i <= n ? "bg-fg" : "bg-panel-2")}
                initial={{ scaleY: 0 }}
                animate={{ scaleY: 1 }}
                transition={{ type: "spring", stiffness: 240, damping: 18, delay: i * 0.07 }}
                style={{ height: `${10 + i * 22}%` }}
              />
            ))}
          </div>
          <p className="text-[13px] text-muted">
            {wifi?.busy ? "Подключается" : connected ? "Подключено" : "Нет подключения"}
          </p>
          <p className="truncate text-[30px] leading-tight font-medium @3xl:text-[36px]">
            {wifi?.busy ?? current ?? "—"}
          </p>
          {wifi?.busy && (
            <div className="mt-4 h-1 max-w-56 overflow-hidden rounded-full bg-panel-2">
              <span
                className="block h-full w-2/5 rounded-full bg-ice"
                style={{ animation: "sweep 1.3s ease-in-out infinite" }}
              />
            </div>
          )}
          {connected && !wifi?.busy && (
            <dl className="mt-4 space-y-1.5">
              {[
                ["Сигнал", `${WORDS[n]!.toLowerCase()}, ${wifi?.rssi} дБм`],
                ["Адрес", wifi?.ip],
                ["Защита", wifi?.secure ? "есть" : "нет, сеть открытая"],
              ].map(([k, v]) => (
                <div key={k} className="flex gap-3">
                  <dt className="w-20 text-muted">{k}</dt>
                  <dd className="tabular">{v}</dd>
                </div>
              ))}
            </dl>
          )}
          <p className="mt-6 flex max-w-[52ch] gap-3 text-[14px] text-soft">
            <TriangleAlert className="mt-0.5 size-[18px] shrink-0 text-fair" aria-hidden /> Панель управляет устройством
            через этот же Wi-Fi. Если новая сеть не заработает, вернуть его можно будет только с самого устройства.
          </p>
        </section>
        <div className="min-w-0 space-y-9">
          <Group title="Рядом" i={2}>
            {networks.length ? (
              networks.map((x) => (
                <motion.div layout="position" key={x.ssid} className="flex min-h-16 items-center gap-2">
                  <button
                    type="button"
                    aria-disabled={!online || !!wifi?.busy || undefined}
                    onClick={() => {
                      if (wifi?.busy) return;
                      setJoin(x);
                      setOpen(true);
                    }}
                    className="flex min-h-14 min-w-0 flex-1 press items-center gap-4 rounded-xl text-left aria-disabled:opacity-45"
                  >
                    <Signal rssi={x.rssi} className="shrink-0" />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate">{x.ssid}</span>
                      {x.saved && <span className="block text-[13.5px] text-muted">Сохранена</span>}
                    </span>
                    {x.secure ? (
                      <Lock className="size-4 shrink-0 text-muted" aria-label="С паролем" />
                    ) : (
                      <span className="shrink-0 text-[13px] text-muted">открытая</span>
                    )}
                  </button>
                  {x.saved && (
                    <Button size="s" look="ghost" disabled={!online} onClick={() => setForget(x.ssid)}>
                      Забыть
                    </Button>
                  )}
                </motion.div>
              ))
            ) : (
              <Empty icon={<WifiOff />} title="Сетей не видно">
                Нажмите «Искать»: устройство осмотрится ещё раз.
              </Empty>
            )}
          </Group>
          {(away.length > 0 || current) && (
            <Group title="Сохранённые" i={3}>
              {[...(current ? [current] : []), ...away].map((s) => (
                <div key={s} className="flex min-h-14 items-center gap-3">
                  <span className="min-w-0 flex-1 truncate">
                    {s}
                    {s === current && <span className="text-muted">, сейчас</span>}
                  </span>
                  <Button size="s" look="ghost" disabled={!online} onClick={() => setForget(s)}>
                    Забыть
                  </Button>
                </div>
              ))}
            </Group>
          )}
        </div>
      </div>
      <JoinSheet key={join?.ssid} network={join} open={open} onClose={() => setOpen(false)} />
      <Confirm
        open={forget !== null}
        onClose={() => setForget(null)}
        title={`Забыть «${forget}»?`}
        action="Забыть"
        danger
        onConfirm={() => forget && void run("wifi_forget", { ssid: forget })}
      >
        {forget === current
          ? "Устройство подключено через неё прямо сейчас. Если другой сохранённой сети рядом нет, связь с панелью пропадёт, и вернуть её можно будет только на самом устройстве."
          : "Чтобы подключиться снова, понадобится пароль."}
      </Confirm>
    </>
  );
}

const KEYS = [
  { value: "WPA2", name: "WPA2" },
  { value: "WPA3", name: "WPA3" },
  { value: "WPA", name: "WPA" },
  { value: "WEP", name: "WEP" },
];

function JoinSheet({ network, open, onClose }: { network: Network | null; open: boolean; onClose: () => void }) {
  const [psk, setPsk] = useState("");
  const [key, setKey] = useState("WPA2");
  const [sure, setSure] = useState(false);
  if (!network) return null;
  const { ssid, secure, saved } = network;
  const needs = secure && !saved;
  const short = needs && key !== "WEP" && psk.length < 8;
  const go = async () => {
    onClose();
    const ok = saved
      ? await run("wifi_select", { ssid })
      : await run("wifi_connect", { ssid, psk: secure ? psk : "", key: secure ? key : "NONE" });
    if (ok) toast(`Подключаемся к «${ssid}»`, { description: "Связь с устройством может ненадолго пропасть." });
  };
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title={ssid}
      footer={
        <Button
          look="solid"
          size="l"
          className="flex-1"
          disabled={!sure || (needs && !psk) || short}
          onClick={() => void go()}
        >
          Подключить
        </Button>
      }
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (sure && !short && !(needs && !psk)) void go();
        }}
      >
        {needs && (
          <div className="mb-6 space-y-5">
            <div>
              <label htmlFor="psk" className="mb-1.5 block text-[14px] text-soft">
                Пароль от Wi-Fi
              </label>
              <input
                id="psk"
                type="password"
                autoComplete="off"
                value={psk}
                onChange={(e) => setPsk(e.target.value)}
                className={inputLook}
                aria-describedby="psk-hint"
              />
              <p id="psk-hint" className="mt-1.5 text-[13px] text-muted">
                {short && psk ? "Не короче 8 знаков" : "Уйдёт прямо на устройство, панель его не хранит."}
              </p>
            </div>
            <div>
              <p className="mb-1.5 text-[14px] text-soft">Защита</p>
              <Select label="Защита" value={key} options={KEYS} onChange={setKey} className="w-full" />
            </div>
          </div>
        )}
        <label className="flex cursor-pointer gap-4 rounded-3xl bg-[color-mix(in_oklab,var(--fair)_13%,transparent)] p-5">
          <input
            type="checkbox"
            checked={sure}
            onChange={(e) => setSure(e.target.checked)}
            className="mt-0.5 size-6 shrink-0 accent-[var(--ice)]"
          />
          <span>
            Понимаю: если «{ssid}» не даст устройству интернет, панель потеряет с ним связь, и чинить придётся на месте.
          </span>
        </label>
      </form>
    </Sheet>
  );
}
