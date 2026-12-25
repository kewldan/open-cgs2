"use client";

import { ArrowDownToLine, Copy, RefreshCw, ScrollText, Search } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { toast } from "sonner";

import { call } from "@/lib/api";
import { count } from "@/lib/format";
import { useOnline, useStore } from "@/lib/store";

import { Button, IconButton } from "../ui/button";
import { Segmented, Select } from "../ui/controls";
import { cx } from "../ui/cx";
import { inputLook } from "../ui/field";
import { Empty, PageTitle, Panel } from "../ui/layout";

const LOGS = [
  { value: "panel", name: "Панель" },
  { value: "sensord", name: "Датчики" },
  { value: "screen", name: "Экран" },
  { value: "supervisor", name: "Запуск" },
  { value: "plug", name: "Розетка" },
  { value: "bt", name: "Bluetooth" },
];

const tone = (line: string) =>
  /\b(error|panic|fatal|failed)\b/i.test(line) ? "text-danger" : /\bwarn(ing)?\b/i.test(line) ? "text-fair" : "";

export function LogsPage() {
  const online = useOnline();
  const linked = useStore((s) => s.link === "open");
  const [name, setName] = useState("panel");
  const [lines, setLines] = useState("200");
  const [query, setQuery] = useState("");
  const [follow, setFollow] = useState(true);
  const [answer, setAnswer] = useState<{ of: string; text: string; error: string | null } | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const of = `${name} ${lines}`;

  const load = useCallback(
    () =>
      call("logs", { name, lines: Number(lines) }).then(
        (v) => setAnswer({ of: `${name} ${lines}`, text: (v as { text?: string } | null)?.text ?? "", error: null }),
        (e: Error) =>
          setAnswer((a) => ({
            of: `${name} ${lines}`,
            text: a?.of === `${name} ${lines}` ? a.text : "",
            error: e.message,
          })),
      ),
    [name, lines],
  );
  useEffect(() => {
    if (!online) return;
    void load();
    if (!follow) return;
    const t = setInterval(() => !document.hidden && void load(), 5000);
    return () => clearInterval(t);
  }, [online, load, follow]);

  const busy = answer?.of !== of;
  const all = (answer?.text ?? "").split("\n").filter(Boolean);
  const shown = query ? all.filter((l) => l.toLowerCase().includes(query.toLowerCase())) : all;
  useLayoutEffect(() => {
    if (follow && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [answer, follow, query]);

  return (
    <>
      <PageTitle
        aside={
          <>
            <IconButton
              label="Скопировать"
              disabled={!shown.length}
              onClick={() =>
                void navigator.clipboard.writeText(shown.join("\n")).then(
                  () => toast.success("Скопировано"),
                  () => toast.error("Браузер не дал скопировать"),
                )
              }
            >
              <Copy className="size-[18px]" />
            </IconButton>
            <IconButton label="Обновить" disabled={!online} onClick={() => void load()}>
              <RefreshCw className={cx("size-[18px]", busy && online && "spin")} />
            </IconButton>
          </>
        }
      >
        Логи
      </PageTitle>
      <div className="mb-4 grid rise gap-3 @5xl:grid-cols-[auto_minmax(0,1fr)_auto]">
        <div className="-mx-[18px] no-bar overflow-x-auto px-[18px] sm:mx-0 sm:px-0">
          <Segmented label="Чей журнал" value={name} onChange={setName} options={LOGS} className="w-max" />
        </div>
        <div className="relative min-w-0">
          <Search
            className="pointer-events-none absolute top-1/2 left-4 size-[18px] -translate-y-1/2 text-muted"
            aria-hidden
          />
          <input
            type="search"
            aria-label="Найти в журнале"
            placeholder="Найти"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            className={`${inputLook} pl-11`}
          />
        </div>
        <div className="flex items-center gap-2">
          <Select
            label="Сколько строк"
            value={lines}
            onChange={setLines}
            options={["100", "200", "500", "1000"].map((v) => ({ value: v, name: `${v} строк` }))}
            className="flex-1 @5xl:w-36"
          />
          <Button look={follow ? "solid" : "tonal"} aria-pressed={follow} onClick={() => setFollow(!follow)}>
            <ArrowDownToLine className="size-4" /> Следить
          </Button>
        </div>
      </div>
      <Panel className="overflow-hidden !rounded-3xl" i={2}>
        {!online && !all.length ? (
          linked ? (
            <Empty icon={<ScrollText />} title="Логи лежат на устройстве">
              Оно сейчас не в сети. Откроем, как только вернётся.
            </Empty>
          ) : (
            <div className="h-80" />
          )
        ) : busy && !all.length ? (
          <div className="space-y-3 p-5" aria-busy="true">
            {[70, 90, 55, 80, 65, 85, 40].map((w) => (
              <div key={w} className="h-4 skeleton rounded" style={{ width: `${w}%` }} />
            ))}
          </div>
        ) : answer?.error && !all.length ? (
          <Empty
            icon={<ScrollText />}
            title="Не получилось прочитать"
            action={<Button onClick={() => void load()}>Ещё раз</Button>}
          >
            {answer.error}
          </Empty>
        ) : !shown.length ? (
          <Empty icon={<ScrollText />} title={query ? "Таких строк нет" : "Журнал пуст"} />
        ) : (
          <div
            ref={box}
            role="log"
            aria-live="off"
            aria-label="Журнал"
            tabIndex={0}
            onScroll={(e) => {
              const el = e.currentTarget;
              // Scrolling up to read stops the following.
              if (follow && el.scrollHeight - el.scrollTop - el.clientHeight > 160) setFollow(false);
            }}
            className={cx(
              "h-[max(240px,calc(100dvh-400px))] overflow-auto p-4 font-mono text-[12.5px] leading-[1.7] outline-offset-[-4px] transition-opacity @5xl:h-[calc(100dvh-270px)] @5xl:min-h-60 short:h-[calc(100dvh-48px)]",
              busy && "opacity-50",
            )}
          >
            {shown.map((l, i) => (
              <div key={i} className={cx("break-words whitespace-pre-wrap", tone(l))}>
                {l}
              </div>
            ))}
          </div>
        )}
      </Panel>
      <p className="mt-3 text-[13px] text-muted">
        {count(shown.length, "строка", "строки", "строк")}. Пароли и токены в журналы не попадают.
      </p>
    </>
  );
}
