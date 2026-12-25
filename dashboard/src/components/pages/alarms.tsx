"use client";

import { AlarmClockPlus, Play, Square, Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

import { type Alarm, DEFAULT_RINGTONE, displayTime } from "@/lib/docs";
import { duration, repeatText, WEEKDAYS, WEEKDAYS_FULL } from "@/lib/format";
import { useNow } from "@/lib/hooks";
import { editDoc, editWithUndo, toggleSound, useDoc, useOnline, useStore } from "@/lib/store";
import { minutesUntil, wallClock } from "@/lib/time";

import { Button, IconButton } from "../ui/button";
import { Select, Switch } from "../ui/controls";
import { cx } from "../ui/cx";
import { Empty, PageTitle, Row } from "../ui/layout";
import { Sheet } from "../ui/overlay";
import { Ticker } from "../ui/ticker";
import { TimeWheel } from "../ui/wheel";

const minuteOf = (a: Alarm) => a.hour * 60 + a.minute;

export function AlarmsPage() {
  const alarms = useDoc("alarms");
  const { timezone } = useDoc("system");
  const wall = wallClock(useNow(10_000), timezone);
  const [draft, setDraft] = useState<Alarm | null>(null);
  const [open, setOpen] = useState(false);
  const sorted = [...alarms].sort((a, b) => minuteOf(a) - minuteOf(b) || a.alarmId - b.alarmId);
  const next = alarms.filter((a) => a.onoff).sort((a, b) => minutesUntil(a, wall) - minutesUntil(b, wall))[0];

  const create = () => {
    setDraft({
      alarmId: Math.max(0, ...alarms.map((a) => a.alarmId)) + 1,
      hour: 7,
      minute: 30,
      displayTime: "07:30",
      repeatDays: [1, 2, 3, 4, 5],
      onoff: true,
      delay: true,
      ringtoneKey: DEFAULT_RINGTONE,
    });
    setOpen(true);
  };
  const remove = (a: Alarm) =>
    editWithUndo("alarms", `Будильник на ${a.displayTime} удалён`, (list) =>
      list.filter((x) => x.alarmId !== a.alarmId),
    );
  const add = (
    <Button look="solid" onClick={create}>
      <AlarmClockPlus className="size-[18px]" /> Новый
    </Button>
  );

  return (
    <>
      <PageTitle docs={["alarms"]} aside={add}>
        Будильники
      </PageTitle>
      {!alarms.length ? (
        <Empty
          icon={<AlarmClockPlus />}
          title="Будильников нет"
          action={
            <Button look="solid" onClick={create}>
              Завести будильник
            </Button>
          }
        >
          Он прозвенит на устройстве, даже если пропадёт интернет.
        </Empty>
      ) : (
        <div className="grid gap-x-9 gap-y-8 @xl:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] @5xl:gap-x-16">
          <section className="rise @xl:sticky @xl:top-10 @xl:self-start" aria-live="polite">
            {next ? (
              <>
                <p className="text-soft">До следующего</p>
                <p className="mt-1 num text-[clamp(56px,17cqi,104px)] leading-[0.95] font-light @xl:text-[clamp(60px,9cqi,132px)]">
                  {duration(minutesUntil(next, wall))}
                </p>
                <p className="mt-4 flex items-center gap-3 text-soft">
                  <span className="lamp w-10" style={{ "--lamp": "var(--ice)" } as React.CSSProperties} />
                  {next.displayTime}, {repeatText(next.repeatDays).toLowerCase()}
                </p>
              </>
            ) : (
              <>
                <p className="text-[30px] leading-tight font-medium">Можно выспаться</p>
                <p className="mt-2 text-soft">Все будильники выключены.</p>
              </>
            )}
          </section>
          <ul className="border-t border-line">
            <AnimatePresence initial={false}>
              {sorted.map((a, i) => (
                <motion.li
                  key={a.alarmId}
                  layout
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  className="overflow-clip border-b border-line"
                >
                  <div className="flex rise items-center gap-4 py-3" style={{ "--i": i + 1 } as React.CSSProperties}>
                    <button
                      type="button"
                      onClick={() => {
                        setDraft(a);
                        setOpen(true);
                      }}
                      aria-label={`Изменить будильник на ${a.displayTime}`}
                      className={cx(
                        "min-w-0 flex-1 press rounded-xl text-left transition-opacity duration-300",
                        !a.onoff && "opacity-45",
                      )}
                    >
                      <Ticker text={a.displayTime} className="num text-[60px] font-light @md:text-[68px]" />
                      <span className="mt-0.5 block text-[14px] text-soft">
                        {repeatText(a.repeatDays)}
                        {a.delay ? "" : ", без «Позже»"}
                      </span>
                    </button>
                    <Switch
                      checked={a.onoff}
                      label={`Будильник на ${a.displayTime}`}
                      onChange={(onoff) =>
                        editDoc("alarms", (list) => list.map((x) => (x.alarmId === a.alarmId ? { ...x, onoff } : x)))
                      }
                    />
                    <IconButton
                      label={`Удалить будильник на ${a.displayTime}`}
                      onClick={() => remove(a)}
                      className="-mr-2 text-muted"
                    >
                      <Trash2 className="size-[18px]" />
                    </IconButton>
                  </div>
                </motion.li>
              ))}
            </AnimatePresence>
          </ul>
        </div>
      )}
      <Editor
        open={open}
        alarm={draft}
        fresh={!!draft && !alarms.some((a) => a.alarmId === draft.alarmId)}
        onChange={setDraft}
        onClose={() => setOpen(false)}
        onSave={(a) => {
          editDoc("alarms", (list) =>
            list.some((x) => x.alarmId === a.alarmId)
              ? list.map((x) => (x.alarmId === a.alarmId ? a : x))
              : [...list, a],
          );
          setOpen(false);
        }}
        onRemove={(a) => {
          setOpen(false);
          remove(a);
        }}
      />
    </>
  );
}

function Editor({
  open,
  alarm,
  fresh,
  onChange,
  onClose,
  onSave,
  onRemove,
}: {
  open: boolean;
  alarm: Alarm | null;
  fresh: boolean;
  onChange: (a: Alarm) => void;
  onClose: () => void;
  onSave: (a: Alarm) => void;
  onRemove: (a: Alarm) => void;
}) {
  const ringtones = useStore((s) => s.state.ringtones) ?? [];
  const playing = useStore((s) => s.sound === "ringtone");
  const online = useOnline();
  const { timezone } = useDoc("system");
  const wall = wallClock(useNow(10_000), timezone);
  if (!alarm) return null;
  const set = (x: Partial<Alarm>) => onChange({ ...alarm, ...x });
  const options = ringtones.map((r) => ({ value: r.key, name: r.name }));
  if (!options.some((o) => o.value === alarm.ringtoneKey))
    options.unshift({ value: alarm.ringtoneKey, name: "Стандартный" });
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title={fresh ? "Новый будильник" : "Будильник"}
      footer={
        <>
          {!fresh && (
            <Button look="danger" size="l" onClick={() => onRemove(alarm)} aria-label="Удалить" className="!px-5">
              <Trash2 className="size-5" />
            </Button>
          )}
          <Button look="solid" size="l" className="flex-1" onClick={() => onSave({ ...alarm, onoff: true })}>
            {fresh ? "Добавить" : "Сохранить"}
          </Button>
        </>
      }
    >
      <TimeWheel
        hour={alarm.hour}
        minute={alarm.minute}
        onChange={(hour, minute) => set({ hour, minute, displayTime: displayTime(hour, minute) })}
      />
      <p className="mt-2 mb-5 text-center text-[14px] text-soft" aria-live="polite">
        Прозвенит через {duration(minutesUntil(alarm, wall))}
      </p>
      <div role="group" aria-label="Дни недели" className="mb-2 grid grid-cols-7 gap-1">
        {WEEKDAYS.map((d, i) => {
          const on = alarm.repeatDays.includes(i + 1);
          return (
            <button
              key={d}
              type="button"
              aria-pressed={on}
              aria-label={WEEKDAYS_FULL[i]}
              onClick={() =>
                set({
                  repeatDays: on
                    ? alarm.repeatDays.filter((x) => x !== i + 1)
                    : [...alarm.repeatDays, i + 1].sort((a, b) => a - b),
                })
              }
              className={cx(
                "h-12 press rounded-2xl text-[15px] font-medium",
                on ? "bg-fg text-bg" : "bg-panel-2 text-soft",
              )}
            >
              {d}
            </button>
          );
        })}
      </div>
      <p className="mb-4 text-[14px] text-muted">
        {alarm.repeatDays.length ? repeatText(alarm.repeatDays) : "Прозвенит один раз и выключится"}
      </p>
      <div className="divide-y divide-line">
        <Row title="Мелодия" stack>
          <div className="flex w-full gap-2">
            <Select
              label="Мелодия"
              value={alarm.ringtoneKey}
              options={options}
              onChange={(ringtoneKey) => set({ ringtoneKey })}
              className="flex-1"
            />
            <Button
              aria-disabled={!online || undefined}
              onClick={() => void toggleSound("ringtone", { kind: "alarm", ringtone: alarm.ringtoneKey })}
              title="Сыграет на устройстве"
            >
              {playing ? <Square className="size-4" /> : <Play className="size-4" />} {playing ? "Стоп" : "Слушать"}
            </Button>
          </div>
        </Row>
        <Row title="Кнопка «Позже»" note="Даст полежать ещё несколько минут">
          <Switch label="Кнопка «Позже»" checked={alarm.delay} onChange={(delay) => set({ delay })} />
        </Row>
      </div>
    </Sheet>
  );
}
