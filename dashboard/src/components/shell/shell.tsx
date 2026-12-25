"use client";

import { Ellipsis, LogOut, Search, Unplug, WifiOff } from "lucide-react";
import { AnimatePresence, LayoutGroup, motion } from "motion/react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useState } from "react";

import { airLevel, levelColor } from "@/lib/air";
import { request } from "@/lib/api";
import { ago } from "@/lib/format";
import { useNow } from "@/lib/hooks";
import { reset, start, useDoc, useStore } from "@/lib/store";
import { setTheme, useTheme } from "@/lib/theme";

import { Segmented } from "../ui/controls";
import { cx } from "../ui/cx";
import { Empty } from "../ui/layout";
import { Sheet } from "../ui/overlay";
import { MessageSheet } from "./message-sheet";
import { ALL, isActive, NAV, type NavItem, PRIMARY } from "./nav";
import { Palette, usePalette } from "./palette";

export function Shell({ children }: { children: React.ReactNode }) {
  const router = useRouter();
  const path = usePathname();
  const signedOut = useStore((s) => s.signedOut);
  const level = useStore((s) => airLevel(s.state.sensors).level);
  const dim = useStore((s) => !s.ready || !s.device.online || s.state.screen?.on === false);
  const [more, setMore] = useState(false);

  useEffect(() => start(), []);
  useEffect(() => {
    if (!signedOut) return;
    reset();
    router.replace("/login/");
  }, [signedOut, router]);
  useEffect(() => {
    document.documentElement.dataset.air = level;
  }, [level]);

  return (
    <LayoutGroup>
      <a
        href="#main"
        className="fixed top-2 left-2 z-70 -translate-y-20 rounded-full bg-fg px-5 py-3 text-bg focus:translate-y-0"
      >
        К содержимому
      </a>
      <div className="ambient" data-dim={dim} aria-hidden>
        <i />
        <i />
      </div>
      <Rail path={path} onMore={() => setMore(true)} />
      <Sidebar path={path} />
      <main
        id="main"
        tabIndex={-1}
        className="min-h-dvh overflow-x-clip pt-[calc(env(safe-area-inset-top)+20px)] pr-[max(18px,env(safe-area-inset-right))] pb-[calc(env(safe-area-inset-bottom)+112px)] pl-[max(18px,env(safe-area-inset-left))] outline-none sm:pt-8 sm:pr-[max(28px,env(safe-area-inset-right))] sm:pb-12 sm:pl-[calc(env(safe-area-inset-left)+108px)] xl:pt-11 xl:pr-12 xl:pl-[300px] short:pt-5"
      >
        <div className="@container mx-auto max-w-[1560px]">
          <Banner />
          <Ready key={path}>{children}</Ready>
        </div>
      </main>
      <Tabs path={path} onMore={() => setMore(true)} />
      <More open={more} onClose={() => setMore(false)} path={path} />
      <Palette />
      <MessageSheet />
    </LayoutGroup>
  );
}

/** The page itself, or what stands in its way. */
function Ready({ children }: { children: React.ReactNode }) {
  const ready = useStore((s) => s.ready);
  const never = useStore((s) => s.ready && s.device.seen === null && Object.keys(s.slots).length === 0);
  if (!ready) return <Loading />;
  if (never)
    return (
      <Empty icon={<Unplug />} title="Устройство ещё ни разу не подключалось">
        Положите на него server.json с адресом этого сервера и токеном. Настройки появятся здесь сами, как только оно
        выйдет на связь.
      </Empty>
    );
  return children;
}

function Loading() {
  return (
    <div aria-busy="true" aria-label="Загрузка" role="status">
      <div className="mb-8 h-10 w-48 skeleton rounded-2xl" />
      <div className="grid gap-8 @3xl:grid-cols-2">
        <div className="aspect-square w-full max-w-[420px] skeleton rounded-[44px]" />
        <div className="space-y-5 pt-4">
          {[90, 70, 80, 60, 75].map((w) => (
            <div key={w} className="h-9 skeleton rounded-xl" style={{ width: `${w}%` }} />
          ))}
        </div>
      </div>
    </div>
  );
}

function Banner() {
  const link = useStore((s) => s.link);
  const ready = useStore((s) => s.ready);
  const { online, seen } = useStore((s) => s.device);
  const now = useNow(10_000);
  const text =
    link === "lost"
      ? {
          icon: <WifiOff className="size-5" />,
          title: "Нет связи с сервером",
          note: "Переподключаемся. Правки сохранятся, как только связь вернётся.",
        }
      : ready && !online && seen !== null
        ? {
            icon: <Unplug className="size-5" />,
            title: "Устройство не в сети",
            note: `Было на связи ${ago(seen, now)}. Настройки можно менять, они применятся позже.`,
          }
        : null;
  return (
    <AnimatePresence initial={false}>
      {text && (
        <motion.div
          key={text.title}
          role="status"
          initial={{ opacity: 0, height: 0 }}
          animate={{ opacity: 1, height: "auto" }}
          exit={{ opacity: 0, height: 0 }}
          className="overflow-hidden"
        >
          <div className="mb-5 flex items-center gap-3.5 rounded-3xl bg-[color-mix(in_oklab,var(--fair)_13%,transparent)] px-5 py-3.5">
            <span className="shrink-0 text-fair">{text.icon}</span>
            <p className="min-w-0">
              <span className="font-medium">{text.title}.</span> <span className="text-soft">{text.note}</span>
            </p>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function DeviceBadge({ compact }: { compact?: boolean }) {
  const name = useDoc("config").device.name;
  const online = useStore((s) => s.link === "open" && s.device.online);
  const level = useStore((s) => airLevel(s.state.sensors).level);
  return (
    <Link
      href="/"
      className={cx("flex items-center gap-3 rounded-2xl", compact ? "justify-center" : "px-3")}
      aria-label={`${name}: ${online ? "в сети" : "не в сети"}`}
    >
      <span className="grid size-11 shrink-0 place-items-end rounded-[14px] bg-black p-2 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.2)]">
        <span
          className="lamp w-full"
          style={{ "--lamp": online ? levelColor(level) : "#55585e" } as React.CSSProperties}
        />
      </span>
      {!compact && (
        <span className="min-w-0">
          <span className="block truncate font-medium">{name}</span>
          <span className="block text-[13px] text-muted">{online ? "В сети" : "Не в сети"}</span>
        </span>
      )}
    </Link>
  );
}

function Sidebar({ path }: { path: string }) {
  return (
    <nav
      aria-label="Разделы"
      className="fixed inset-y-0 left-0 z-30 no-bar hidden w-[256px] flex-col overflow-y-auto px-4 py-7 xl:flex"
    >
      <DeviceBadge />
      <button
        type="button"
        onClick={() => usePalette.setState({ open: true })}
        className="mx-1 mt-6 mb-2 flex h-11 shrink-0 press items-center gap-3 rounded-2xl bg-panel px-3 text-muted hover:bg-panel-2"
      >
        <Search className="size-[18px]" aria-hidden /> <span className="flex-1 text-left">Найти</span>{" "}
        <kbd className="font-sans text-[13px]">⌘K</kbd>
      </button>
      {NAV.map((group, g) => (
        <ul key={group[0]!.href} className={cx("space-y-0.5", g > 0 && "mt-4")}>
          {group.map((n) => {
            const on = isActive(path, n.href);
            return (
              <li key={n.href}>
                <Link
                  href={n.href}
                  aria-current={on ? "page" : undefined}
                  className={cx(
                    "relative flex h-11 items-center gap-3.5 rounded-2xl px-4 transition-colors",
                    on ? "text-fg" : "text-soft hover:text-fg",
                  )}
                >
                  {on && <motion.span layoutId="side" className="absolute inset-0 rounded-2xl glass" />}
                  <n.icon className="relative size-[19px]" strokeWidth={on ? 2.2 : 1.8} aria-hidden />
                  <span className="relative">{n.name}</span>
                </Link>
              </li>
            );
          })}
        </ul>
      ))}
      <div className="mt-auto pt-6">
        <Preferences />
      </div>
    </nav>
  );
}

function RailLink({ item, on }: { item: NavItem; on: boolean }) {
  return (
    <Link
      href={item.href}
      aria-current={on ? "page" : undefined}
      className={cx(
        "relative flex h-12 w-full shrink-0 flex-col items-center justify-center gap-0.5 rounded-2xl transition-colors",
        on ? "text-fg" : "text-muted hover:text-fg",
      )}
    >
      {on && <motion.span layoutId="rail" className="absolute inset-0 rounded-2xl glass" />}
      <item.icon className="relative size-5" strokeWidth={on ? 2.2 : 1.8} aria-hidden />
      <span className="relative text-[11px] leading-tight">{item.short ?? item.name}</span>
    </Link>
  );
}

/** Tablets, small computers and a phone on its side. */
function Rail({ path, onMore }: { path: string; onMore: () => void }) {
  const hidden = !PRIMARY.some((n) => isActive(path, n.href));
  return (
    <nav
      aria-label="Разделы"
      className="fixed inset-y-0 left-0 z-30 ml-[env(safe-area-inset-left)] no-bar hidden w-[92px] flex-col items-center gap-0.5 overflow-y-auto px-2 pt-5 pb-3 sm:flex xl:hidden short:pt-3"
    >
      <div className="mb-2 short:hidden">
        <DeviceBadge compact />
      </div>
      <div className="contents short:hidden">
        {ALL.map((n) => (
          <RailLink key={n.href} item={n} on={isActive(path, n.href)} />
        ))}
      </div>
      <div className="hidden w-full flex-col gap-1 short:flex">
        {PRIMARY.map((n) => (
          <RailLink key={n.href} item={n} on={isActive(path, n.href)} />
        ))}
      </div>
      <button
        type="button"
        onClick={onMore}
        className={cx(
          "mt-auto flex h-13 w-full shrink-0 press flex-col items-center justify-center gap-0.5 rounded-2xl",
          hidden ? "short:text-fg" : "",
          "text-muted",
        )}
      >
        <Ellipsis className="size-5" aria-hidden />
        <span className="text-[11px] leading-tight">Ещё</span>
      </button>
    </nav>
  );
}

function Tabs({ path, onMore }: { path: string; onMore: () => void }) {
  const inMore = !PRIMARY.some((n) => isActive(path, n.href));
  const look =
    "relative flex h-15 min-w-0 flex-1 flex-col items-center justify-center gap-1 rounded-[22px] transition-colors";
  return (
    <nav
      aria-label="Разделы"
      className="fixed inset-x-3 bottom-[calc(env(safe-area-inset-bottom)+10px)] z-30 flex rounded-[28px] bg-pop/92 p-1 shadow-[inset_0_0_0_1px_var(--line),0_12px_40px_rgb(0_0_0/0.4)] backdrop-blur-md sm:hidden"
    >
      {PRIMARY.map((n) => {
        const on = isActive(path, n.href);
        return (
          <Link
            key={n.href}
            href={n.href}
            aria-current={on ? "page" : undefined}
            className={cx(look, on ? "text-fg" : "text-muted")}
          >
            {on && <motion.span layoutId="tab" className="absolute inset-0 rounded-[24px] bg-panel-2" />}
            <n.icon className="relative size-[21px]" strokeWidth={on ? 2.2 : 1.8} aria-hidden />
            <span className="relative max-w-full truncate text-[clamp(9.5px,2.95vw,11px)] leading-none">
              {n.short ?? n.name}
            </span>
          </Link>
        );
      })}
      <button type="button" onClick={onMore} className={cx(look, "press", inMore ? "text-fg" : "text-muted")}>
        {inMore && <motion.span layoutId="tab" className="absolute inset-0 rounded-[24px] bg-panel-2" />}
        <Ellipsis className="relative size-[21px]" aria-hidden />
        <span className="relative text-[11px] leading-none">Ещё</span>
      </button>
    </nav>
  );
}

function More({ open, onClose, path }: { open: boolean; onClose: () => void; path: string }) {
  return (
    <Sheet open={open} onClose={onClose} title="Все разделы">
      <ul className="grid grid-cols-3 gap-2">
        {ALL.map((n, i) => (
          <li key={n.href} className="rise" style={{ "--i": i / 2 } as React.CSSProperties}>
            <Link
              href={n.href}
              onClick={onClose}
              aria-current={isActive(path, n.href) ? "page" : undefined}
              className={cx(
                "flex h-22 press flex-col items-center justify-center gap-2 rounded-3xl text-center text-[13px] leading-tight",
                isActive(path, n.href) ? "bg-fg text-bg" : "bg-panel-2",
              )}
            >
              <n.icon className="size-[22px]" strokeWidth={1.8} aria-hidden />
              {n.short ?? n.name}
            </Link>
          </li>
        ))}
      </ul>
      <div className="mt-6">
        <Preferences />
      </div>
    </Sheet>
  );
}

function Preferences() {
  const theme = useTheme();
  return (
    <div className="space-y-2">
      <Segmented
        small
        label="Оформление"
        value={theme}
        onChange={setTheme}
        options={[
          { value: "dark", name: "Тёмная" },
          { value: "light", name: "Светлая" },
          { value: "system", name: "Авто" },
        ]}
      />
      <button
        type="button"
        onClick={() =>
          void request("POST", "/logout")
            .catch(() => {})
            .finally(() => useStore.setState({ signedOut: true }))
        }
        className="flex h-11 w-full press items-center gap-3 rounded-2xl px-4 text-muted hover:text-fg"
      >
        <LogOut className="size-[18px]" aria-hidden /> Выйти
      </button>
    </div>
  );
}
