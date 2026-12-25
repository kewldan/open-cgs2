"use client";

import { Check, CircleAlert, CloudUpload, Hourglass, LoaderCircle } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useShallow } from "zustand/react/shallow";

import { DOC_TITLES, type DocName } from "@/lib/docs";
import { discard, resend, useOnline, useStore } from "@/lib/store";
import { type SyncState, syncState } from "@/lib/sync";

import { Button } from "./button";
import { cx } from "./cx";

const LOOK: Record<SyncState, { text: string; Icon: typeof Check; tone: string }> = {
  applied: { text: "Применено", Icon: Check, tone: "text-good" },
  saving: { text: "Сохраняем", Icon: CloudUpload, tone: "text-ice" },
  applying: { text: "Применяется", Icon: LoaderCircle, tone: "text-ice" },
  waiting: { text: "Ждёт устройство", Icon: Hourglass, tone: "text-fair" },
  error: { text: "Ошибка", Icon: CircleAlert, tone: "text-danger" },
};
const WORST: SyncState[] = ["error", "saving", "waiting", "applying", "applied"];

/** Where the page's settings are on their way to the device. */
export function SyncChip({ docs, className }: { docs: DocName[]; className?: string }) {
  const online = useOnline();
  const ready = useStore((s) => s.ready);
  const states = useStore(useShallow((s) => docs.map((d) => syncState(s.slots[d], online))));
  const errors = useStore(
    useShallow((s) => docs.map((d) => s.slots[d]?.draft?.error ?? s.slots[d]?.doc?.error ?? null)),
  );
  if (!ready) return null;
  const state = WORST.find((w) => states.includes(w)) ?? "applied";
  const { text, Icon, tone } = LOOK[state];
  const broken = states.indexOf("error");
  return (
    <div className={cx("flex min-w-0 flex-wrap items-center gap-2", className)}>
      <div
        role="status"
        className="relative inline-flex h-8 items-center overflow-hidden rounded-full bg-panel-2 pr-3.5 pl-2.5 text-[13px]"
      >
        <AnimatePresence mode="popLayout" initial={false}>
          <motion.span
            key={state}
            className="inline-flex items-center gap-1.5 whitespace-nowrap"
            initial={{ y: 18, opacity: 0 }}
            animate={{ y: 0, opacity: 1 }}
            exit={{ y: -18, opacity: 0 }}
          >
            <Icon className={cx("size-4", tone, state === "applying" && "spin")} aria-hidden />
            {text}
          </motion.span>
        </AnimatePresence>
      </div>
      {broken >= 0 && (
        <div className="flex min-w-0 appear flex-wrap items-center gap-x-2 gap-y-1">
          <span className="min-w-0 text-[14px] text-danger">
            {docs.length > 1 && `${DOC_TITLES[docs[broken]!]}: `}
            {errors[broken]}
          </span>
          <Button size="s" onClick={() => void resend(docs[broken]!)}>
            Повторить
          </Button>
          <ResetDraft doc={docs[broken]!} />
        </div>
      )}
    </div>
  );
}

function ResetDraft({ doc }: { doc: DocName }) {
  const draft = useStore((s) => !!s.slots[doc]?.draft);
  return draft ? (
    <Button size="s" look="ghost" onClick={() => discard(doc)}>
      Отменить правку
    </Button>
  ) : null;
}
