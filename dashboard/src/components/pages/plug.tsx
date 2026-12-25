"use client";

import { Bluetooth, Power, RotateCcw, Unplug } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

import { num } from "@/lib/format";
import { useVisible } from "@/lib/hooks";
import { digitsOf, formatCode, validCode } from "@/lib/matter";
import { run, useOnline, useStore } from "@/lib/store";

import { Spark } from "../charts/line-chart";
import { Button, OpButton } from "../ui/button";
import { cx } from "../ui/cx";
import { inputLook } from "../ui/field";
import { Empty, PageTitle, Panel } from "../ui/layout";
import { Confirm } from "../ui/overlay";
import { Ticker } from "../ui/ticker";

export function PlugPage() {
  const plug = useStore((s) => s.state.plug);
  return (
    <>
      <PageTitle>Розетка</PageTitle>
      {!plug ? (
        <Empty icon={<Unplug />} title="Устройство ещё не рассказало о розетке">
          Это бывает сразу после включения или в старой прошивке.
        </Empty>
      ) : (
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={plug.paired ? "on" : plug.pairing ? "pairing" : "code"}
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -10, transition: { duration: 0.15 } }}
          >
            {plug.paired ? <Paired /> : plug.pairing ? <Pairing text={plug.pairing} /> : <Pair error={plug.error} />}
          </motion.div>
        </AnimatePresence>
      )}
    </>
  );
}

function Paired() {
  const plug = useStore((s) => s.state.plug)!;
  const watts = useStore((s) => s.live);
  const online = useOnline();
  const [ref, visible] = useVisible<HTMLDivElement>();
  const [asked, setAsked] = useState(false);
  const on = !!plug.on;
  const reachable = online && plug.online !== false;
  const line = watts.map((p) => p.watts).filter((w) => w !== null);
  return (
    <div className="grid items-center gap-x-16 gap-y-10 @xl:grid-cols-2 @5xl:gap-x-28">
      <div ref={ref} className="relative mx-auto aspect-square w-full max-w-[min(340px,64dvh)] @5xl:max-w-[420px]">
        {on &&
          reachable &&
          visible &&
          [0, 1].map((i) => (
            <span
              key={i}
              aria-hidden
              className="absolute inset-[12%] rounded-full shadow-[inset_0_0_0_2px_var(--good)]"
              style={{ animation: `ripple 3.2s ${i * 1.6}s ease-out infinite backwards` }}
            />
          ))}
        <motion.button
          type="button"
          role="switch"
          aria-checked={on}
          aria-label={plug.name ?? "Розетка"}
          aria-disabled={!reachable || undefined}
          onClick={() => void run("plug", { on: !on })}
          whileTap={{ scale: 0.94 }}
          transition={{ type: "spring", stiffness: 420, damping: 17 }}
          className={cx(
            "absolute inset-[9%] grid place-items-center rounded-full transition-[background-color,box-shadow,color] duration-500 aria-disabled:opacity-40",
            on
              ? "bg-good text-[#00210e] shadow-[0_0_90px_color-mix(in_oklab,var(--good)_45%,transparent),inset_0_2px_0_rgb(255_255_255/0.5)]"
              : "text-soft glass",
          )}
        >
          <Power className="size-[30%]" strokeWidth={1.6} aria-hidden />
        </motion.button>
      </div>
      <div className="min-w-0">
        <p className="text-soft">{plug.name ?? "Розетка"}</p>
        <p className="mt-0.5 text-[30px] leading-tight font-medium" aria-live="polite">
          {!reachable ? (online ? "Не отвечает" : "Нет связи с устройством") : on ? "Включена" : "Выключена"}
        </p>
        <div className="mt-7 flex items-end gap-3">
          <span className="text-[104px] @5xl:text-[132px]">
            <Ticker text={num(plug.watts, 1)} className="num font-light" />
          </span>
          <span className="mb-4 text-muted">Вт</span>
        </div>
        {line.length > 8 ? (
          <Spark values={line} color="var(--good)" className="mt-4 h-20 w-full appear" />
        ) : (
          <div className="mt-4 h-20 border-b border-line" />
        )}
        <p className="mt-2 text-[13px] text-muted">
          {line.length > 8 ? "С момента, как вы открыли панель" : "Собираем график, ещё пара секунд"}
        </p>
        <dl className="mt-7 flex gap-12">
          {(
            [
              ["Напряжение", num(plug.volts, 1), "В"],
              ["Ток", num(plug.amps, 2), "А"],
            ] as const
          ).map(([name, v, unit]) => (
            <div key={name}>
              <dt className="text-[14px] text-muted">{name}</dt>
              <dd className="mt-1 flex items-end gap-1.5">
                <Ticker text={v} className="num text-[40px] font-light" />
                <span className="mb-1 text-[14px] text-muted">{unit}</span>
              </dd>
            </div>
          ))}
        </dl>
        <Button look="danger" className="mt-9" disabled={!online} onClick={() => setAsked(true)}>
          <Unplug className="size-[18px]" /> Отвязать розетку
        </Button>
      </div>
      <Confirm
        open={asked}
        onClose={() => setAsked(false)}
        title="Отвязать розетку?"
        action="Отвязать"
        danger
        onConfirm={() => void run("plug_unpair", {}, "Розетка отвязана")}
      >
        Устройство перестанет ею управлять. Чтобы вернуть, понадобятся режим сопряжения и код настройки.
      </Confirm>
    </div>
  );
}

function Pairing({ text }: { text: string }) {
  return (
    <div className="mx-auto max-w-md py-8 text-center" role="status">
      <div className="relative mx-auto mb-10 grid size-48 place-items-center">
        {[0, 1, 2].map((i) => (
          <span
            key={i}
            aria-hidden
            className="absolute inset-6 rounded-full bg-ice/25"
            style={{ animation: `ripple 2.4s ${i * 0.8}s ease-out infinite backwards` }}
          />
        ))}
        <span className="relative grid size-24 place-items-center rounded-full bg-ice text-on-ice">
          <Bluetooth className="size-10" aria-hidden />
        </span>
      </div>
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.p
          key={text}
          initial={{ opacity: 0, y: 14 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: -14 }}
          className="text-[24px] font-medium"
        >
          {text}
        </motion.p>
      </AnimatePresence>
      <p className="mt-3 text-muted">Обычно это занимает до минуты. Держите розетку рядом с монитором.</p>
    </div>
  );
}

const STEPS = [
  "Вставьте розетку Matter недалеко от монитора.",
  "Переведите её в режим сопряжения: обычно надо подержать кнопку, пока не замигает.",
  "Введите 11 цифр с её корпуса или коробки.",
];

function Pair({ error }: { error: string | undefined }) {
  const [code, setCode] = useState("");
  const digits = digitsOf(code);
  const full = digits.length === 11;
  const bad = full && !validCode(code);
  return (
    <div className="grid gap-x-9 gap-y-8 @xl:grid-cols-2 @5xl:gap-x-16">
      <div>
        <p className="max-w-[22ch] text-[28px] leading-[1.12] font-medium @3xl:text-[36px]">
          Монитор сам подружится с розеткой по Bluetooth
        </p>
        <ol className="mt-6 space-y-4">
          {STEPS.map((s, i) => (
            <li key={s} className="flex rise gap-4" style={{ "--i": i + 1 } as React.CSSProperties}>
              <span className="w-5 shrink-0 num text-[26px] leading-none text-muted">{i + 1}</span>
              <span className="text-soft">{s}</span>
            </li>
          ))}
        </ol>
      </div>
      <Panel className="self-start p-6 @3xl:p-8" i={3}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (full && !bad) void run("plug_pair", { code: digits });
          }}
        >
          <label htmlFor="code" className="mb-2 block text-[14px] text-soft">
            Код настройки
          </label>
          <input
            id="code"
            inputMode="numeric"
            autoComplete="off"
            value={formatCode(code)}
            onChange={(e) => setCode(e.target.value)}
            placeholder="0000-000-0000"
            aria-invalid={bad || undefined}
            aria-describedby="code-note"
            className={cx(
              inputLook,
              "!h-19 text-center num !text-[clamp(32px,8cqi,44px)] tracking-wide tabular",
              bad && "animate-[shake_0.4s]",
            )}
          />
          <p
            id="code-note"
            role={bad || error ? "alert" : undefined}
            className={cx("mt-2 min-h-5 text-[14px]", bad || error ? "text-danger" : "text-muted")}
          >
            {bad
              ? "В коде опечатка: контрольная цифра не сходится."
              : error
                ? `В прошлый раз не вышло: ${error}`
                : full
                  ? "Код похож на правильный."
                  : `Осталось ${11 - digits.length}`}
          </p>
          <OpButton
            op="plug_pair"
            args={{ code: digits }}
            look="solid"
            size="l"
            disabled={!full || bad}
            className="mt-4 w-full"
          >
            {error ? <RotateCcw className="size-[18px]" /> : <Bluetooth className="size-[18px]" />}{" "}
            {error ? "Попробовать ещё раз" : "Подключить"}
          </OpButton>
        </form>
      </Panel>
    </div>
  );
}
