"use client";

import { Dialog } from "@base-ui/react/dialog";
import { CornerDownLeft, Moon, Search, Sun } from "lucide-react";
import { motion } from "motion/react";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useRef, useState } from "react";
import { create } from "zustand";

import { setTheme } from "@/lib/theme";

import { cx } from "../ui/cx";
import { ACTIONS } from "./actions";
import { ALL } from "./nav";

export const usePalette = create(() => ({ open: false }));
const setOpen = (open: boolean) => usePalette.setState({ open });

interface Item {
  id: string;
  name: string;
  words: string;
  group: string;
  icon: typeof Moon;
  run: () => void;
}

export function Palette() {
  const { open } = usePalette();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.code === "KeyK") {
        e.preventDefault();
        setOpen(!usePalette.getState().open);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Portal>
        <Dialog.Backdrop className="backdrop z-60" />
        <Dialog.Popup className="pop fixed inset-x-4 top-[12dvh] z-60 mx-auto flex max-h-[70dvh] max-w-[560px] flex-col overflow-hidden rounded-[26px] outline-none short:top-3 short:max-h-[calc(100dvh-24px)]">
          <Dialog.Title className="sr-only">Быстрые команды</Dialog.Title>
          <Commands />
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

function Commands() {
  const router = useRouter();
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const items = useMemo<Item[]>(
    () => [
      ...ALL.map((n) => ({
        id: n.href,
        name: n.name,
        words: n.words,
        group: "Страницы",
        icon: n.icon,
        run: () => router.push(n.href),
      })),
      ...ACTIONS.map((a) => ({ id: a.id, name: a.name, words: a.words, group: "Действия", icon: a.icon, run: a.do })),
      {
        id: "dark",
        name: "Тёмная тема",
        words: "оформление",
        group: "Оформление",
        icon: Moon,
        run: () => setTheme("dark"),
      },
      {
        id: "light",
        name: "Светлая тема",
        words: "оформление",
        group: "Оформление",
        icon: Sun,
        run: () => setTheme("light"),
      },
    ],
    [router],
  );
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const found = items.filter((i) => words.every((w) => `${i.name} ${i.words} ${i.group}`.toLowerCase().includes(w)));
  const active = Math.min(at, found.length - 1);
  const go = (n: number) => {
    const next = (n + found.length) % found.length;
    setAt(next);
    list.current?.querySelector(`#cmd-${next}`)?.scrollIntoView({ block: "nearest" });
  };
  const pick = (item: Item | undefined) => {
    if (!item) return;
    setOpen(false);
    item.run();
  };
  return (
    <>
      <div className="flex shrink-0 items-center gap-3 border-b border-line px-5">
        <Search className="size-5 text-muted" aria-hidden />
        <input
          role="combobox"
          aria-expanded="true"
          aria-controls="commands"
          aria-activedescendant={found.length ? `cmd-${active}` : undefined}
          aria-label="Найти страницу или команду"
          placeholder="Страница или команда"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              if (found.length) go(active + (e.key === "ArrowDown" ? 1 : -1));
            }
            if (e.key === "Enter") pick(found[active]);
          }}
          className="h-15 min-w-0 flex-1 bg-transparent text-[17px] outline-none placeholder:text-muted"
        />
      </div>
      <div id="commands" role="listbox" aria-label="Команды" ref={list} className="min-h-0 overflow-y-auto p-2">
        {found.map((item, i) => (
          <div key={item.id}>
            {item.group !== found[i - 1]?.group && (
              <p className="px-3 pt-3 pb-1 text-[13px] text-muted">{item.group}</p>
            )}
            {/* The keyboard works from the field. */}
            <div
              id={`cmd-${i}`}
              role="option"
              tabIndex={-1}
              aria-selected={i === active}
              onPointerMove={() => setAt(i)}
              onClick={() => pick(item)}
              onKeyDown={(e) => e.key === "Enter" && pick(item)}
              className="relative flex h-11 items-center gap-3 rounded-xl px-3"
            >
              {i === active && (
                <motion.span
                  layoutId="command"
                  className="absolute inset-0 rounded-xl bg-panel-2"
                  transition={{ type: "spring", stiffness: 700, damping: 45 }}
                />
              )}
              <item.icon className={cx("relative size-[18px]", i === active ? "text-fg" : "text-muted")} aria-hidden />
              <span className="relative flex-1 truncate">{item.name}</span>
              {i === active && <CornerDownLeft className="relative size-4 text-muted" aria-hidden />}
            </div>
          </div>
        ))}
        {!found.length && <p className="py-10 text-center text-muted">Ничего не нашлось</p>}
      </div>
    </>
  );
}
