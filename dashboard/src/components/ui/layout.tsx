"use client";

import { Collapsible } from "@base-ui/react/collapsible";
import { ChevronDown } from "lucide-react";
import { useId } from "react";

import type { DocName } from "@/lib/docs";

import { cx } from "./cx";
import { SyncChip } from "./sync-chip";

export function PageTitle({ children, docs, aside }: { children: string; docs?: DocName[]; aside?: React.ReactNode }) {
  return (
    <header className="mb-6 flex min-h-11 rise flex-wrap items-center gap-x-4 gap-y-2 lg:mb-9">
      <h1 className="text-[30px] leading-tight font-medium tracking-[-0.02em] lg:text-[38px]">{children}</h1>
      {docs && <SyncChip docs={docs} />}
      {aside && <div className="ml-auto flex items-center gap-2">{aside}</div>}
    </header>
  );
}

/** Rows under a heading, on the page itself rather than in a card. */
export function Group({
  title,
  note,
  children,
  i = 0,
  aside,
  className,
}: {
  title?: string;
  note?: React.ReactNode;
  children: React.ReactNode;
  i?: number;
  aside?: React.ReactNode;
  className?: string;
}) {
  const id = useId();
  return (
    <section
      className={cx("rise", className)}
      style={{ "--i": i } as React.CSSProperties}
      aria-labelledby={title ? id : undefined}
    >
      {title && (
        <div className="mb-1 flex min-h-11 items-center gap-3">
          <h2 id={id} className="flex-1 text-[19px] font-medium">
            {title}
          </h2>
          {aside}
        </div>
      )}
      {note && <p className="-mt-1.5 mb-3 max-w-[60ch] text-[14px] text-muted">{note}</p>}
      <div className="divide-y divide-line">{children}</div>
    </section>
  );
}

export function Row({
  title,
  note,
  children,
  stack,
  icon,
}: {
  title: React.ReactNode;
  note?: React.ReactNode;
  children?: React.ReactNode;
  stack?: boolean;
  icon?: React.ReactNode;
}) {
  return (
    <div className={cx("flex min-h-16 gap-x-4 gap-y-3 py-3", stack ? "flex-col" : "items-center")}>
      <div className="flex min-w-0 flex-1 items-center gap-3.5">
        {icon && <span className="shrink-0 text-muted">{icon}</span>}
        <div className="min-w-0">
          <div>{title}</div>
          {note && <div className="mt-0.5 text-[13.5px] text-muted">{note}</div>}
        </div>
      </div>
      {children}
    </div>
  );
}

/** The one instrument a page is about. */
export function Panel({
  children,
  className,
  i = 0,
  style,
}: {
  children: React.ReactNode;
  className?: string;
  i?: number;
  style?: React.CSSProperties;
}) {
  return (
    <div className={cx("rise rounded-[32px] glass", className)} style={{ "--i": i, ...style } as React.CSSProperties}>
      {children}
    </div>
  );
}

/** Shows its content only while `open`, sliding. */
export function Reveal({ open, children }: { open: boolean; children: React.ReactNode }) {
  return (
    <Collapsible.Root open={open} render={<div />}>
      <Collapsible.Panel className="fold">{children}</Collapsible.Panel>
    </Collapsible.Root>
  );
}

/** A heading that opens what is under it. */
export function Section({
  id,
  icon,
  title,
  summary,
  open,
  onToggle,
  children,
  docs,
  i = 0,
}: {
  id: string;
  icon: React.ReactNode;
  title: string;
  summary: React.ReactNode;
  open: boolean;
  onToggle: () => void;
  children: React.ReactNode;
  docs: DocName[];
  i?: number;
}) {
  return (
    <Collapsible.Root
      open={open}
      onOpenChange={onToggle}
      id={id}
      render={<section />}
      className="rise scroll-mt-24 border-b border-line"
      style={{ "--i": i } as React.CSSProperties}
    >
      <h2>
        <Collapsible.Trigger className="group flex min-h-19 w-full items-center gap-4 py-3 text-left">
          <span className="grid size-11 shrink-0 place-items-center rounded-2xl bg-panel-2 transition-[transform,background-color,color] duration-500 ease-spring group-data-panel-open:scale-108 group-data-panel-open:bg-fg group-data-panel-open:text-bg">
            {icon}
          </span>
          <span className="min-w-0 flex-1">
            <span className="block text-[17px] font-medium">{title}</span>
            <span className="block truncate text-[14px] text-muted">{summary}</span>
          </span>
          <ChevronDown
            className="size-5 shrink-0 text-muted transition-transform duration-500 ease-spring group-data-panel-open:rotate-180"
            aria-hidden
          />
        </Collapsible.Trigger>
      </h2>
      <Collapsible.Panel className="fold">
        <div className="@container pt-1 pb-8 xl:pl-15">
          <SyncChip docs={docs} className="mb-3" />
          {children}
        </div>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
}

export function Empty({
  icon,
  title,
  children,
  action,
}: {
  icon: React.ReactNode;
  title: string;
  children?: React.ReactNode;
  action?: React.ReactNode;
}) {
  return (
    <div className="flex rise flex-col items-center px-6 py-14 text-center">
      <div className="mb-4 text-muted [&_svg]:size-10 [&_svg]:stroke-[1.25]">{icon}</div>
      <p className="text-[18px] font-medium">{title}</p>
      {children && <p className="mt-1.5 max-w-[42ch] text-muted">{children}</p>}
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}
