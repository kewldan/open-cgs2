"use client";

import {
  AlarmClock,
  BatteryMedium,
  Bitcoin,
  ChevronLeft,
  ChevronRight,
  Clock,
  Download,
  GitBranch,
  Landmark,
  Music,
  Plug,
  Server,
  Wind,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState } from "react";

import type { IslandKey, PageId } from "@/lib/docs";
import { editDoc, useDoc } from "@/lib/store";

import { PageFace } from "../twin/pages";
import { type Island, Twin } from "../twin/twin";
import { IconButton } from "../ui/button";
import { Segmented, Switch } from "../ui/controls";
import { cx } from "../ui/cx";
import { Group, PageTitle, Row } from "../ui/layout";
import { Sortable } from "../ui/sortable";

const PAGES: Record<PageId, { name: string; note: string; icon: typeof Plug }> = {
  crypto: { name: "Криптовалюты", note: "Курсы и портфель", icon: Bitcoin },
  rates: { name: "Курсы валют", note: "Банк России", icon: Landmark },
  github: { name: "GitHub", note: "Вклад и проверки", icon: GitBranch },
  omniflow: { name: "Omniflow", note: "Состояние сервисов", icon: Server },
  spotify: { name: "Spotify", note: "Что играет", icon: Music },
  plug: { name: "Розетка", note: "Кнопка и ватты", icon: Plug },
};
const ISLAND: Record<IslandKey, { name: string; note: string; icon: typeof Plug; sample: Island }> = {
  update: {
    name: "Обновление",
    note: "Ход загрузки и установки",
    icon: Download,
    sample: {
      kind: "update",
      title: "Скачивается",
      text: "Новая версия",
      color: "#2d9bff",
      progress: 62,
      icon: <Download />,
    },
  },
  alarm: {
    name: "Отложенный будильник",
    note: "Сколько осталось до повтора",
    icon: AlarmClock,
    sample: { kind: "alarm", title: "Ещё 8:42", text: "Будильник отложен", color: "#ff9f0a", icon: <AlarmClock /> },
  },
  music: {
    name: "Музыка",
    note: "Что играет в Spotify",
    icon: Music,
    sample: { kind: "music", title: "Название трека", text: "Исполнитель", color: "#1ed760", icon: <Music /> },
  },
  co2: {
    name: "CO₂ выше порога",
    note: "Пора открыть окно",
    icon: Wind,
    sample: { kind: "co2", title: "1240 ppm", text: "Откройте окно", color: "#ffc22d", icon: <Wind /> },
  },
};

type Shown = { what: "home" } | { what: "page"; id: PageId } | { what: "island"; key: IslandKey };

export function PagesPage() {
  const ui = useDoc("ui");
  const [shown, setShown] = useState<Shown>({ what: "home" });
  const set = (x: Partial<typeof ui>) => editDoc("ui", (d) => ({ ...d, ...x }));
  const strip: Shown[] = [
    { what: "home" },
    ...ui.pages.filter((p) => p.on).map((p) => ({ what: "page", id: p.id }) as const),
  ];
  const at = strip.findIndex(
    (s) => s.what === shown.what && (s.what !== "page" || shown.what !== "page" || s.id === shown.id),
  );
  const turn = (d: number) => setShown(strip[(Math.max(0, at) + d + strip.length) % strip.length]!);
  return (
    <>
      <PageTitle docs={["ui"]}>Страницы и остров</PageTitle>
      <div className="grid gap-x-14 gap-y-9 @xl:grid-cols-[minmax(0,4fr)_minmax(0,5fr)] @5xl:grid-cols-[minmax(0,400px)_minmax(0,1fr)]">
        <div className="mx-auto w-full max-w-[280px] @xl:sticky @xl:top-8 @xl:max-w-[400px] @xl:self-start">
          <Twin on level={900} island={shown.what === "island" ? ISLAND[shown.key].sample : null} expanded>
            {shown.what === "page" ? (
              <AnimatePresence mode="popLayout" initial={false}>
                <motion.div
                  key={shown.id}
                  initial={{ x: "100%" }}
                  animate={{ x: 0 }}
                  exit={{ x: "-100%" }}
                  transition={{ type: "spring", stiffness: 260, damping: 30 }}
                  className="absolute inset-0 bg-[#151517]"
                >
                  <PageFace id={shown.id} />
                </motion.div>
              </AnimatePresence>
            ) : undefined}
          </Twin>
          <p className="mt-4 text-center text-[13px] text-muted" aria-live="polite">
            {shown.what === "home"
              ? "Главный экран"
              : shown.what === "page"
                ? `${PAGES[shown.id].name}: набросок страницы`
                : `Остров: ${ISLAND[shown.key].name.toLowerCase()}, пример`}
          </p>
          <div className="mt-1 flex items-center justify-center gap-1" role="group" aria-label="Предпросмотр">
            <IconButton label="Предыдущая страница" onClick={() => turn(-1)}>
              <ChevronLeft className="size-5" />
            </IconButton>
            {strip.map((s, i) => (
              <span
                key={s.what === "page" ? s.id : "home"}
                aria-hidden
                className={cx(
                  "mx-1 h-2 rounded-full transition-[width,background-color] duration-400 ease-spring",
                  i === at ? "w-6 bg-fg" : "w-2 bg-panel-3",
                )}
              />
            ))}
            <IconButton label="Следующая страница" onClick={() => turn(1)}>
              <ChevronRight className="size-5" />
            </IconButton>
          </div>
        </div>
        <div className="grid min-w-0 content-start gap-x-14 gap-y-9 @6xl:grid-cols-2">
          <Group
            title="Страницы"
            note="Идут после стандартных, в этом порядке. Потяните за ручку, чтобы переставить."
            i={1}
          >
            <Sortable items={ui.pages} onChange={(pages) => set({ pages })} label="Порядок страниц">
              {(p) => {
                const { name, note, icon: Icon } = PAGES[p.id];
                return (
                  <div className="flex min-h-16 items-center gap-3">
                    <button
                      type="button"
                      onClick={() => setShown({ what: "page", id: p.id })}
                      aria-label={`Показать «${name}»`}
                      className={cx(
                        "flex min-h-14 min-w-0 flex-1 press items-center gap-3.5 rounded-xl text-left transition-opacity",
                        !p.on && "opacity-45",
                      )}
                    >
                      <Icon className="size-5 shrink-0 text-muted" aria-hidden />
                      <span className="min-w-0">
                        <span className="block truncate">{name}</span>
                        <span className="block truncate text-[13.5px] text-muted">{note}</span>
                      </span>
                    </button>
                    <Switch
                      label={name}
                      checked={p.on}
                      onChange={(v) => {
                        set({ pages: ui.pages.map((x) => (x.id === p.id ? { ...x, on: v } : x)) });
                        setShown(v ? { what: "page", id: p.id } : { what: "home" });
                      }}
                    />
                  </div>
                );
              }}
            </Sortable>
          </Group>
          <div className="space-y-9">
            <Group
              title="Остров"
              note="Чёрная капсула сверху показывает, что происходит. Нажмите на строку, чтобы увидеть пример."
              i={2}
            >
              {(Object.keys(ISLAND) as IslandKey[]).map((key) => {
                const { name, note, icon: Icon } = ISLAND[key];
                return (
                  <div key={key} className="flex min-h-16 items-center gap-3">
                    <button
                      type="button"
                      onClick={() => setShown({ what: "island", key })}
                      className="flex min-h-14 min-w-0 flex-1 press items-center gap-3.5 rounded-xl text-left"
                    >
                      <Icon className="size-5 shrink-0 text-muted" aria-hidden />
                      <span className="min-w-0">
                        <span className="block">{name}</span>
                        <span className="block text-[13.5px] text-muted">{note}</span>
                      </span>
                    </button>
                    <Switch
                      label={name}
                      checked={ui.island[key]}
                      onChange={(v) => {
                        set({ island: { ...ui.island, [key]: v } });
                        if (v) setShown({ what: "island", key });
                      }}
                    />
                  </div>
                );
              })}
            </Group>
            <Group title="Часы и батарея" i={3}>
              <Row icon={<Clock className="size-5" />} title="Формат времени">
                <Segmented
                  small
                  label="Формат времени"
                  value={ui.clock24 ? "24" : "12"}
                  onChange={(v) => {
                    set({ clock24: v === "24" });
                    setShown({ what: "home" });
                  }}
                  options={[
                    { value: "24", name: "24 ч" },
                    { value: "12", name: "12 ч" },
                  ]}
                  className="w-36 shrink-0"
                />
              </Row>
              <Row icon={<BatteryMedium className="size-5" />} title="Процент заряда">
                <Switch
                  label="Процент заряда"
                  checked={ui.battery_percentage}
                  onChange={(v) => {
                    set({ battery_percentage: v });
                    setShown({ what: "home" });
                  }}
                />
              </Row>
            </Group>
          </div>
        </div>
      </div>
    </>
  );
}
