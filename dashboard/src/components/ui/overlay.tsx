"use client";

import { AlertDialog } from "@base-ui/react/alert-dialog";
import { Drawer } from "@base-ui/react/drawer";
import { X } from "lucide-react";
import { animate, motion, useMotionValue, useTransform } from "motion/react";
import { useRef, useState } from "react";
import { toast } from "sonner";

import { useMedia } from "@/lib/hooks";
import { useOnline } from "@/lib/hooks-store";
import { OFFLINE } from "@/lib/store";

import { Button } from "./button";
import { cx } from "./cx";

/** From below on a phone, swiped away; from the side on a computer. */
export function Sheet({
  open,
  onClose,
  title,
  description,
  children,
  footer,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: React.ReactNode;
  children: React.ReactNode;
  footer?: React.ReactNode;
}) {
  const side = useMedia("(min-width: 640px)");
  return (
    <Drawer.Root open={open} onOpenChange={(o) => !o && onClose()} swipeDirection={side ? "right" : "down"}>
      <Drawer.VirtualKeyboardProvider>
        <Drawer.Portal>
          <Drawer.Backdrop className="backdrop z-50" />
          <Drawer.Viewport className="fixed inset-x-0 top-0 bottom-[var(--drawer-keyboard-inset,0px)] z-50 flex items-end sm:items-stretch sm:justify-end">
            <Drawer.Popup className="sheet relative flex max-h-[calc(100%-12px)] w-full flex-col rounded-t-[32px] outline-none sm:max-h-none sm:w-[min(440px,72vw)] sm:rounded-none sm:rounded-l-[32px] sm:pr-[env(safe-area-inset-right)]">
              <div className="mx-auto mt-2.5 h-1 w-10 shrink-0 rounded-full bg-panel-3 sm:hidden" aria-hidden />
              <header className="flex shrink-0 items-center gap-3 px-5 pt-2 pb-2 sm:px-7 sm:pt-6 short:pt-3">
                <Drawer.Title className="flex-1 text-[20px] font-medium">{title}</Drawer.Title>
                <Drawer.Close
                  aria-label="Закрыть"
                  className="-mr-2 grid size-11 press place-items-center rounded-full text-muted hover:bg-panel-2 hover:text-fg"
                >
                  <X className="size-5" />
                </Drawer.Close>
              </header>
              <Drawer.Content
                className={cx(
                  "min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 pt-2 sm:px-7",
                  footer ? "pb-4" : "pb-[calc(env(safe-area-inset-bottom)+24px)]",
                )}
              >
                {description && <Drawer.Description className="mb-5 text-soft">{description}</Drawer.Description>}
                {children}
              </Drawer.Content>
              {footer && (
                <div className="flex shrink-0 gap-2 px-5 pt-3 pb-[calc(env(safe-area-inset-bottom)+16px)] sm:px-7 sm:pb-7">
                  {footer}
                </div>
              )}
            </Drawer.Popup>
          </Drawer.Viewport>
        </Drawer.Portal>
      </Drawer.VirtualKeyboardProvider>
    </Drawer.Root>
  );
}

export function Confirm({
  open,
  onClose,
  title,
  children,
  action,
  onConfirm,
  danger,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: React.ReactNode;
  action: string;
  onConfirm: () => void;
  danger?: boolean;
}) {
  return (
    <AlertDialog.Root open={open} onOpenChange={(o) => !o && onClose()}>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className="backdrop z-60" />
        <AlertDialog.Popup className="pop fixed inset-x-4 top-1/2 z-60 mx-auto max-w-[400px] -translate-y-1/2 rounded-[28px] p-6 outline-none">
          <AlertDialog.Title className="text-[20px] leading-tight font-medium">{title}</AlertDialog.Title>
          <AlertDialog.Description render={<div />} className="mt-2 text-soft">
            {children}
          </AlertDialog.Description>
          <div className="mt-6 flex gap-2">
            <Button className="flex-1" onClick={onClose}>
              Отмена
            </Button>
            <Button
              className="flex-1"
              look={danger ? "danger" : "solid"}
              onClick={() => {
                onClose();
                onConfirm();
              }}
            >
              {action}
            </Button>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}

const HOLD = 1.3;

/** Does it only when held for a moment. The keyboard holds too: Space or Enter. */
export function HoldButton({
  children,
  icon,
  onDone,
  danger,
  className,
}: {
  children: string;
  icon: React.ReactNode;
  onDone: () => void;
  danger?: boolean;
  className?: string;
}) {
  const online = useOnline();
  const reduced = useMedia("(prefers-reduced-motion: reduce)");
  const progress = useMotionValue(0);
  const x = useTransform(progress, (p) => `${(p - 1) * 100}%`);
  const run = useRef<ReturnType<typeof animate> | null>(null);
  const [state, setState] = useState<"idle" | "held" | "done">("idle");
  const start = () => {
    if (state !== "idle") return;
    if (!online) {
      toast.warning("Устройство не в сети", { description: OFFLINE });
      return;
    }
    setState("held");
    run.current = animate(progress, 1, {
      duration: HOLD * (1 - progress.get()),
      ease: "linear",
      onComplete: () => {
        setState("done");
        navigator.vibrate?.(30);
        onDone();
        setTimeout(() => {
          setState("idle");
          animate(progress, 0, { duration: 0.4 });
        }, 1200);
      },
    });
  };
  const stop = () => {
    if (state !== "held") return;
    run.current?.stop();
    setState("idle");
    animate(progress, 0, { duration: 0.3 });
  };
  return (
    <button
      type="button"
      aria-disabled={!online || undefined}
      aria-label={`${children}: удерживайте`}
      onPointerDown={(e) => e.button === 0 && start()}
      onPointerUp={stop}
      onPointerLeave={stop}
      onPointerCancel={stop}
      onContextMenu={(e) => e.preventDefault()}
      onKeyDown={(e) => {
        if (e.key !== " " && e.key !== "Enter") return;
        e.preventDefault();
        if (!e.repeat) start();
      }}
      onKeyUp={stop}
      onBlur={stop}
      className={cx(
        "relative flex h-14 press items-center gap-3 overflow-hidden rounded-2xl px-5 text-left font-medium select-none aria-disabled:opacity-45",
        danger ? "bg-danger-soft text-danger" : "bg-panel-2",
        className,
      )}
    >
      <motion.span
        className={cx("absolute inset-0", danger ? "bg-danger/30" : "bg-panel-3")}
        style={{ x }}
        aria-hidden
      />
      <span className="relative">{icon}</span>
      <span className="relative flex-1">{children}</span>
      <span className="relative text-[13px] opacity-70">
        {state === "done" ? "Готово" : state === "held" ? (reduced ? "Держите…" : "Ещё чуть-чуть") : "удерживайте"}
      </span>
    </button>
  );
}
