"use client";

import { LoaderCircle } from "lucide-react";
import { type ComponentProps, useState } from "react";

import type { Calls, Op } from "@/lib/api";
import { useOnline } from "@/lib/hooks-store";
import { OFFLINE, run } from "@/lib/store";

import { cx } from "./cx";

const LOOKS = {
  solid: "bg-fg text-bg",
  tonal: "bg-panel-2 text-fg hover:bg-panel-3",
  ghost: "text-soft hover:bg-panel-2 hover:text-fg",
  danger: "bg-danger-soft text-danger",
};
export interface ButtonProps extends ComponentProps<"button"> {
  look?: keyof typeof LOOKS;
  size?: "s" | "m" | "l";
  busy?: boolean;
}

export function Button({
  look = "tonal",
  size = "m",
  busy,
  className,
  children,
  type = "button",
  disabled,
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      disabled={disabled || busy}
      aria-busy={busy || undefined}
      className={cx(
        "relative inline-flex shrink-0 press items-center justify-center gap-2 rounded-full font-medium whitespace-nowrap select-none disabled:opacity-45 aria-disabled:opacity-45",
        size === "s" ? "h-11 px-4 text-[14px] pointer-fine:h-9" : size === "m" ? "h-11 px-5" : "h-13 px-7 text-[16px]",
        LOOKS[look],
        className,
      )}
      {...rest}
    >
      <span className={cx("inline-flex items-center gap-2 transition-opacity", busy && "opacity-0")}>{children}</span>
      {busy && <LoaderCircle className="absolute size-5 spin" aria-hidden />}
    </button>
  );
}

export function IconButton({ label, className, ...rest }: Omit<ButtonProps, "size"> & { label: string }) {
  return <Button aria-label={label} title={label} className={cx("size-11 !px-0", className)} look="ghost" {...rest} />;
}

/** A button of the device: away, it stays visible and explains itself instead of doing nothing. */
export function OpButton<O extends Op>({
  op,
  args,
  done,
  after,
  ...rest
}: Omit<ButtonProps, "onClick"> & { op: O; args: Calls[O]; done?: string; after?: () => void }) {
  const online = useOnline();
  const [busy, setBusy] = useState(false);
  return (
    <Button
      {...rest}
      busy={busy || rest.busy}
      aria-disabled={!online || undefined}
      title={online ? rest.title : OFFLINE}
      onClick={async () => {
        setBusy(true);
        const ok = await run(op, args, done);
        setBusy(false);
        if (ok) after?.();
      }}
    />
  );
}
