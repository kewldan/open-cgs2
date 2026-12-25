"use client";

import { Select as S } from "@base-ui/react/select";
import { Slider as SliderBase } from "@base-ui/react/slider";
import { Switch as SwitchBase } from "@base-ui/react/switch";
import { Check, ChevronsUpDown, Minus, Plus } from "lucide-react";
import { motion } from "motion/react";
import { useId, useState } from "react";

import { cx } from "./cx";

export function Switch({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (on: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <SwitchBase.Root
      checked={checked}
      onCheckedChange={onChange}
      disabled={disabled}
      aria-label={label}
      className="group relative h-[30px] w-[52px] shrink-0 rounded-full bg-panel-3 transition-colors duration-300 before:absolute before:-inset-x-1 before:-inset-y-[7px] data-checked:bg-ice data-disabled:opacity-40"
    >
      <SwitchBase.Thumb className="absolute top-[3px] left-[3px] h-6 w-6 origin-left rounded-full bg-white shadow-[0_2px_6px_rgb(0_0_0/0.35)] transition-transform duration-500 ease-spring group-active:scale-x-115 data-checked:origin-right data-checked:translate-x-[22px]" />
    </SwitchBase.Root>
  );
}

interface SliderProps {
  value: number;
  min: number;
  max: number;
  step?: number;
  largeStep?: number;
  onChange: (value: number) => void;
  onCommit?: (value: number) => void;
  label: string;
  text?: (value: number) => string;
  className?: string;
  tall?: boolean;
  color?: string;
  icon?: React.ReactNode;
}

/** A thick bar that fills up, as the device's own; its whole height takes the finger. */
export function Slider({
  value,
  min,
  max,
  step = 1,
  largeStep,
  onChange,
  onCommit,
  label,
  text,
  className,
  tall,
  color = "var(--fg)",
  icon,
}: SliderProps) {
  const share = (value - min) / (max - min);
  return (
    <SliderBase.Root
      value={value}
      min={min}
      max={max}
      step={step}
      largeStep={largeStep ?? step * 10}
      onValueChange={(v) => onChange(v as number)}
      onValueCommitted={(v) => onCommit?.(v as number)}
      thumbAlignment="edge"
      className={className}
    >
      <SliderBase.Control
        className={cx("group relative flex w-full touch-pan-y items-center select-none", tall ? "h-18" : "h-11")}
      >
        <SliderBase.Track
          className={cx(
            "relative w-full overflow-hidden bg-panel-3 transition-[transform] duration-300 ease-glide group-active:scale-y-[1.06]",
            tall ? "h-18 rounded-3xl outline-offset-3 outline-ice has-focus-visible:outline-2" : "h-3 rounded-full",
          )}
        >
          <span
            className="absolute inset-0 origin-left transition-opacity"
            style={{
              background: color,
              transform: tall
                ? `translateX(${(share - 1) * 100}%)`
                : `translateX(calc(${(share - 1) * 100}% + ${(1 - share) * 14}px))`,
            }}
          />
          {icon && (
            <span className="pointer-events-none absolute inset-y-0 left-5 grid place-items-center text-white mix-blend-difference">
              {icon}
            </span>
          )}
          <SliderBase.Thumb
            aria-label={label}
            getAriaValueText={(_, v) => (text ? text(v) : String(v))}
            className={cx(
              "rounded-full",
              tall
                ? "h-9 w-6 before:absolute before:inset-y-0 before:left-[3px] before:w-1 before:rounded-full before:bg-bg/50"
                : "size-3 outline-offset-[9px] outline-ice has-focus-visible:outline-2",
            )}
          />
        </SliderBase.Track>
        {!tall && (
          <span className="pointer-events-none absolute inset-x-3" aria-hidden>
            <span
              className="absolute top-1/2 -mt-3 -ml-3 size-6 rounded-full bg-white shadow-[0_2px_8px_rgb(0_0_0/0.4)] transition-transform duration-300 ease-spring group-active:scale-120"
              style={{ left: `${share * 100}%` }}
            />
          </span>
        )}
      </SliderBase.Control>
    </SliderBase.Root>
  );
}

/** One choice of a few; the pill slides over. */
export function Segmented<T extends string | number>({
  value,
  options,
  onChange,
  label,
  className,
  small,
  even,
}: {
  value: T;
  options: { value: T; name: React.ReactNode; label?: string }[];
  onChange: (value: T) => void;
  label: string;
  className?: string;
  small?: boolean;
  /** All of one width. */
  even?: boolean;
}) {
  const id = useId();
  const move = (e: React.KeyboardEvent, i: number) => {
    const d =
      e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const n = (i + d + options.length) % options.length;
    onChange(options[n]!.value);
    (e.currentTarget.parentElement?.children[n] as HTMLElement | undefined)?.focus();
  };
  return (
    <div role="radiogroup" aria-label={label} className={cx("flex rounded-full bg-panel-2 p-1", className)}>
      {options.map((o, i) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={on}
            aria-label={o.label}
            tabIndex={on || (i === 0 && !options.some((x) => x.value === value)) ? 0 : -1}
            onClick={() => onChange(o.value)}
            onKeyDown={(e) => move(e, i)}
            className={cx(
              "reach relative rounded-full text-[14px] font-medium whitespace-nowrap transition-colors duration-200",
              even ? "min-w-0 flex-1 !px-0" : "flex-auto",
              small ? "h-9 px-3" : "h-10 px-2.5 sm:px-4",
              on ? "text-bg" : "text-soft hover:text-fg",
            )}
          >
            {on && (
              <motion.span
                layoutId={id}
                className="absolute inset-0 rounded-full bg-fg"
                transition={{ type: "spring", stiffness: 520, damping: 38 }}
              />
            )}
            <span className="relative">{o.name}</span>
          </button>
        );
      })}
    </div>
  );
}

export function Select<T extends string>({
  value,
  options,
  onChange,
  label,
  className,
  filter,
}: {
  value: T;
  options: { value: T; name: string }[];
  onChange: (value: T) => void;
  label: string;
  className?: string;
  /** A field to narrow the list down, for long lists. */
  filter?: boolean;
}) {
  const [query, setQuery] = useState("");
  const shown = query
    ? options.filter((o) => `${o.name} ${o.value}`.toLowerCase().includes(query.toLowerCase()))
    : options;
  return (
    <S.Root
      value={value}
      items={options.map((o) => ({ value: o.value, label: o.name }))}
      onValueChange={(v) => v !== null && onChange(v as T)}
      onOpenChange={(open) => open && setQuery("")}
    >
      <S.Trigger
        aria-label={label}
        className={cx(
          "flex h-11 min-w-0 press items-center gap-2 rounded-full bg-panel-2 pr-3 pl-4 text-left font-medium hover:bg-panel-3",
          className,
        )}
      >
        <S.Value className="min-w-0 flex-1 truncate" />
        <ChevronsUpDown className="size-4 shrink-0 text-muted" aria-hidden />
      </S.Trigger>
      <S.Portal>
        <S.Positioner sideOffset={6} alignItemWithTrigger={false} className="z-60 outline-none" align="end">
          <S.Popup className="pop max-h-[min(22rem,var(--available-height))] min-w-[max(var(--anchor-width),13rem)] overflow-y-auto overscroll-contain rounded-2xl p-1.5 outline-none">
            {filter && (
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) =>
                  !["Escape", "ArrowDown", "ArrowUp", "Enter", "Tab"].includes(e.key) && e.stopPropagation()
                }
                placeholder="Найти"
                aria-label="Найти в списке"
                className="sticky top-0 z-1 mb-1 h-11 w-full rounded-xl bg-pop px-3 shadow-[inset_0_0_0_1px_var(--line)] outline-none focus:shadow-[inset_0_0_0_2px_var(--ice)]"
              />
            )}
            {shown.map((o) => (
              <S.Item
                key={o.value}
                value={o.value}
                className="flex min-h-11 cursor-pointer items-center gap-3 rounded-xl px-3 outline-none select-none data-highlighted:bg-panel-2"
              >
                <S.ItemText className="flex-1">{o.name}</S.ItemText>
                <S.ItemIndicator>
                  <Check className="size-4 text-ice" aria-hidden />
                </S.ItemIndicator>
              </S.Item>
            ))}
            {shown.length === 0 && <p className="px-3 py-4 text-center text-muted">Ничего не нашлось</p>}
          </S.Popup>
        </S.Positioner>
      </S.Portal>
    </S.Root>
  );
}

/** A number changed step by step; holding a button goes on. */
export function Stepper({
  value,
  min,
  max,
  step = 1,
  onChange,
  label,
  text,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  label: string;
  text: (value: number) => string;
}) {
  const digits = (String(step).split(".")[1] ?? "").length;
  const go = (d: number) => {
    const next = Number(Math.min(max, Math.max(min, value + d * step)).toFixed(digits));
    if (next !== value) onChange(next);
  };
  const button = (d: number, Icon: typeof Minus) => (
    <button
      type="button"
      tabIndex={-1}
      aria-hidden
      disabled={d < 0 ? value <= min : value >= max}
      onClick={() => go(d)}
      className="grid size-11 press place-items-center rounded-full bg-panel-2 text-soft hover:bg-panel-3 disabled:opacity-35"
    >
      <Icon className="size-4" />
    </button>
  );
  return (
    <div className="flex shrink-0 items-center gap-1">
      {button(-1, Minus)}
      <div
        role="spinbutton"
        tabIndex={0}
        aria-label={label}
        aria-valuenow={value}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuetext={text(value)}
        onKeyDown={(e) => {
          const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 10, PageDown: -10 }[e.key];
          if (!d) return;
          e.preventDefault();
          go(d);
        }}
        className="min-w-18 rounded-xl px-1 text-center num text-[24px] leading-10 tabular"
      >
        {text(value)}
      </div>
      {button(1, Plus)}
    </div>
  );
}
