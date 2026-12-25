"use client";

import { Activity, CircleAlert, Download, Plug2, SlidersHorizontal, Smartphone, Unplug, Zap } from "lucide-react";
import { motion } from "motion/react";
import { useCallback, useEffect, useRef, useState } from "react";

import { type PanelEvent, request } from "@/lib/api";
import { DOC_TITLES, type DocName } from "@/lib/docs";
import { useStore } from "@/lib/store";

import { Button } from "../ui/button";
import { Segmented } from "../ui/controls";
import { cx } from "../ui/cx";
import { Empty, PageTitle } from "../ui/layout";

const OPS: Record<string, string> = {
  screen: "Переключили экран",
  reboot: "Перезагрузили устройство",
  poweroff: "Выключили устройство",
  restart_screen: "Перезапустили экран",
  restart_sensors: "Перезапустили датчики",
  update_check: "Проверили обновления",
  test_sound: "Проверили звук",
  stop_sound: "Остановили звук",
  fireworks: "Запустили салют",
  message: "Отправили сообщение на экран",
  wifi_scan: "Искали сети Wi-Fi",
  wifi_connect: "Подключали новую сеть",
  wifi_select: "Сменили сеть Wi-Fi",
  wifi_forget: "Забыли сеть Wi-Fi",
  plug: "Переключили розетку",
  plug_pair: "Подключали розетку",
  plug_unpair: "Отвязали розетку",
  logs: "Читали логи",
  history: "Запросили историю",
};
const LOOK: Record<PanelEvent["kind"], { icon: typeof Activity; tone?: string }> = {
  online: { icon: Plug2, tone: "text-good" },
  offline: { icon: Unplug, tone: "text-fair" },
  panel: { icon: SlidersHorizontal },
  device: { icon: Smartphone },
  call: { icon: Zap },
  update: { icon: Download, tone: "text-ice" },
  error: { icon: CircleAlert, tone: "text-danger" },
};

function describe(e: PanelEvent): string {
  const doc = DOC_TITLES[e.name as DocName] ?? e.name ?? "";
  switch (e.kind) {
    case "online":
      return "Устройство на связи";
    case "offline":
      return "Устройство пропало из сети";
    case "panel":
      return `Настройки из панели: ${doc}`;
    case "device":
      return `Изменили на устройстве: ${doc}`;
    case "call":
      return OPS[e.name ?? ""] ?? `Команда ${e.name}`;
    case "update":
      return "Обновление прошивки";
    case "error":
      return `Ошибка: ${DOC_TITLES[e.name as DocName] ?? OPS[e.name ?? ""] ?? e.name ?? "устройство"}`;
  }
}

const FILTERS = {
  all: null,
  changes: ["panel", "device"],
  calls: ["call", "update"],
  link: ["online", "offline", "error"],
} as const;
type Filter = keyof typeof FILTERS;

export function ActivityPage() {
  const live = useStore((s) => s.events);
  const [old, setOld] = useState<PanelEvent[] | null>(null);
  const [state, setState] = useState<"idle" | "loading" | "end" | { error: string }>("loading");
  const [filter, setFilter] = useState<Filter>("all");
  const end = useRef<HTMLDivElement>(null);

  const load = useCallback(
    (before?: number) =>
      request<{ events: PanelEvent[] }>("GET", `/events${before ? `?before=${before}` : ""}`).then(
        ({ events }) => {
          setOld((o) => (before ? [...(o ?? []), ...events] : events));
          setState(events.length < 50 ? "end" : "idle");
        },
        (e: Error) => setState({ error: e.message }),
      ),
    [],
  );
  useEffect(() => void load(), [load]);
  const last = old?.at(-1)?.id;
  const more = useCallback(() => {
    setState("loading");
    void load(last);
  }, [load, last]);
  // The next page comes when its end is near.
  useEffect(() => {
    if (state !== "idle" || !end.current) return;
    const o = new IntersectionObserver(([e]) => e?.isIntersecting && more(), { rootMargin: "400px" });
    o.observe(end.current);
    return () => o.disconnect();
  }, [state, more]);

  const ids = new Set(old?.map((e) => e.id));
  const kinds = FILTERS[filter] as readonly string[] | null;
  const events = [...live.filter((e) => !ids.has(e.id)), ...(old ?? [])].filter(
    (e) => !kinds || kinds.includes(e.kind),
  );
  const day = (ms: number) =>
    new Date(ms).toLocaleDateString("ru-RU", { weekday: "long", day: "numeric", month: "long" });
  const days: { name: string; events: PanelEvent[] }[] = [];
  for (const e of events) {
    const name = day(e.at);
    if (days.at(-1)?.name !== name) days.push({ name, events: [] });
    days.at(-1)!.events.push(e);
  }
  const failed = typeof state === "object" ? state.error : null;
  return (
    <>
      <PageTitle>События</PageTitle>
      <Segmented
        label="Что показать"
        value={filter}
        onChange={setFilter}
        options={[
          { value: "all", name: "Все" },
          { value: "changes", name: "Правки" },
          { value: "calls", name: "Команды" },
          { value: "link", name: "Связь" },
        ]}
        className="mb-8 max-w-md rise"
      />
      {old && !events.length && state === "end" && <Empty icon={<Activity />} title="Пока ничего не происходило" />}
      <div className="space-y-9">
        {days.map((d, k) => (
          <section key={d.name} className="grid gap-x-10 gap-y-2 @3xl:grid-cols-[180px_minmax(0,720px)]">
            <h2 className="rise text-[17px] font-medium first-letter:uppercase @3xl:sticky @3xl:top-10 @3xl:self-start">
              {d.name}
            </h2>
            <ul className="relative before:absolute before:top-4 before:bottom-4 before:left-[19px] before:w-px before:bg-line">
              {d.events.map((e, i) => {
                const { icon: Icon, tone } = LOOK[e.kind] ?? { icon: Activity };
                return (
                  <motion.li
                    key={e.id}
                    layout="position"
                    initial={{ opacity: 0, x: -14 }}
                    animate={{ opacity: 1, x: 0 }}
                    transition={{ delay: k === 0 ? Math.min(i, 12) * 0.03 : 0 }}
                    className="relative flex min-h-13 items-center gap-4"
                  >
                    <span
                      className={cx(
                        "z-1 grid size-10 shrink-0 place-items-center rounded-full bg-pop shadow-[inset_0_0_0_1px_var(--line)]",
                        tone,
                      )}
                    >
                      <Icon className="size-[17px]" aria-hidden />
                    </span>
                    <span className="min-w-0 flex-1 py-1.5">
                      <span className="block">{describe(e)}</span>
                      {e.text && <span className="block text-[13.5px] break-words text-muted">{e.text}</span>}
                    </span>
                    <time
                      dateTime={new Date(e.at).toISOString()}
                      className="self-start pt-3.5 text-[13.5px] text-muted tabular"
                    >
                      {new Date(e.at).toLocaleTimeString("ru-RU", { hour: "2-digit", minute: "2-digit" })}
                    </time>
                  </motion.li>
                );
              })}
            </ul>
          </section>
        ))}
      </div>
      <div ref={end} className="mt-6">
        {state === "loading" && (
          <div className="space-y-3" aria-busy="true">
            {[60, 75, 50].map((w) => (
              <div key={w} className="h-10 max-w-2xl skeleton rounded-2xl" style={{ width: `${w}%` }} />
            ))}
          </div>
        )}
        {failed && (
          <Empty icon={<CircleAlert />} title="События не загрузились" action={<Button onClick={more}>Ещё раз</Button>}>
            {failed}
          </Empty>
        )}
        {state === "end" && events.length > 0 && (
          <p className="py-4 text-center text-[14px] text-muted">Дальше записей нет</p>
        )}
      </div>
    </>
  );
}
