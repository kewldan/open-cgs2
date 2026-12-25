"use client";

import { Eye, EyeOff, KeyRound } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useId, useRef, useState } from "react";

import { type Secret, secretState } from "@/lib/secrets";

import { Button } from "./button";
import { cx } from "./cx";

export const inputLook =
  "h-12 w-full min-w-0 rounded-2xl bg-panel-2 px-4 text-fg outline-none transition-shadow placeholder:text-muted focus:shadow-[inset_0_0_0_2px_var(--ice)] aria-invalid:shadow-[inset_0_0_0_2px_var(--danger)]";

export function FieldShell({
  label,
  hint,
  error,
  id,
  children,
}: {
  label: string;
  hint?: React.ReactNode;
  error?: string | null;
  id: string;
  children: React.ReactNode;
}) {
  return (
    <div className="min-w-0">
      <label htmlFor={id} className="mb-1.5 block text-[14px] text-soft">
        {label}
      </label>
      {children}
      <AnimatePresence initial={false} mode="popLayout">
        {error ? (
          <motion.p
            key="e"
            id={`${id}-hint`}
            role="alert"
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            className="mt-1.5 text-[13px] text-danger"
          >
            {error}
          </motion.p>
        ) : hint ? (
          <motion.p
            key="h"
            id={`${id}-hint`}
            initial={false}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="mt-1.5 text-[13px] text-muted"
          >
            {hint}
          </motion.p>
        ) : null}
      </AnimatePresence>
    </div>
  );
}

interface TextProps extends Omit<React.ComponentProps<"input">, "value" | "onChange"> {
  label: string;
  value: string;
  onChange: (value: string) => void;
  hint?: React.ReactNode;
  /** Why a text is not taken; such a text stays in the field and is not saved. */
  check?: (value: string) => string | null;
  error?: string | null;
}

/** A text that saves itself. While it has the focus it shows what is typed, whatever arrives. */
export function TextField({ label, value, onChange, hint, check, error, className, ...rest }: TextProps) {
  const id = useId();
  const [typed, setTyped] = useState<string | null>(null);
  const shown = typed ?? value;
  const problem = error ?? (typed !== null ? check?.(typed) : null) ?? null;
  return (
    <FieldShell label={label} hint={hint} error={problem} id={id}>
      <input
        id={id}
        value={shown}
        aria-invalid={problem ? true : undefined}
        aria-describedby={hint || problem ? `${id}-hint` : undefined}
        spellCheck={false}
        autoComplete="off"
        autoCapitalize="none"
        className={cx(inputLook, className)}
        onChange={(e) => {
          setTyped(e.target.value);
          if (!check?.(e.target.value)) onChange(e.target.value);
        }}
        onBlur={() => typed !== null && !check?.(typed) && setTyped(null)}
        {...rest}
      />
    </FieldShell>
  );
}

/** A number typed in; out of range it is not saved. */
export function NumberField({
  value,
  onChange,
  min,
  max,
  decimals,
  ...rest
}: Omit<TextProps, "value" | "onChange" | "check" | "min" | "max"> & {
  value: number;
  onChange: (v: number) => void;
  min: number;
  max: number;
  decimals?: boolean;
}) {
  const parse = (s: string) => (s.trim() === "" ? NaN : Number(s.replace(",", ".")));
  return (
    <TextField
      {...rest}
      value={String(value).replace(".", ",")}
      inputMode={decimals ? "decimal" : "numeric"}
      check={(s) => {
        const n = parse(s);
        if (!Number.isFinite(n) || (!decimals && !Number.isInteger(n))) return "Нужно число";
        if (n >= min && n <= max) return null;
        return max === Infinity || max >= 1e9 ? `Не меньше ${min}` : `От ${min} до ${max}`;
      }}
      onChange={(s) => onChange(parse(s))}
    />
  );
}

/** A secret: set or not, never shown; typing replaces it once confirmed. */
export function SecretField({
  label,
  value,
  onChange,
  hint,
  placeholder,
  multiline,
}: {
  label: string;
  value: Secret;
  onChange: (value: Secret) => void;
  hint?: React.ReactNode;
  placeholder?: string;
  multiline?: boolean;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState("");
  const [visible, setVisible] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const set = secretState(value) !== "unset";
  const close = () => {
    setOpen(false);
    setTyped("");
    setVisible(false);
    requestAnimationFrame(() => button.current?.focus());
  };
  const save = () => {
    if (typed.trim()) onChange(typed.trim());
    close();
  };
  if (!open)
    return (
      <div>
        <p id={id} className="mb-1.5 text-[14px] text-soft">
          {label}
        </p>
        <div className="flex h-12 appear items-center gap-2 rounded-2xl bg-panel-2 pr-1 pl-4">
          <KeyRound className={cx("size-4 shrink-0", set ? "text-good" : "text-muted")} aria-hidden />
          <span className={cx("flex-1", !set && "text-muted")}>{set ? "Задан" : "Не задан"}</span>
          {set && (
            <Button look="ghost" size="s" onClick={() => onChange("")} aria-label={`${label}: очистить`}>
              Очистить
            </Button>
          )}
          <Button ref={button} size="s" onClick={() => setOpen(true)} aria-describedby={id}>
            {set ? "Заменить" : "Задать"}
          </Button>
        </div>
        {hint && <p className="mt-1.5 text-[13px] text-muted">{hint}</p>}
      </div>
    );
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        save();
      }}
    >
      <FieldShell label={label} id={id} hint={hint}>
        <div className="flex appear gap-2">
          <div className="relative min-w-0 flex-1">
            <input
              id={id}
              // eslint-disable-next-line jsx-a11y/no-autofocus -- the field opens where the pressed button was
              autoFocus
              type={visible || multiline ? "text" : "password"}
              autoComplete="new-password"
              spellCheck={false}
              value={typed}
              placeholder={placeholder ?? (set ? "Новое значение" : "")}
              onChange={(e) => setTyped(e.target.value)}
              onKeyDown={(e) => {
                if (e.key !== "Escape") return;
                e.stopPropagation();
                close();
              }}
              className={cx(inputLook, "pr-12")}
            />
            <button
              type="button"
              onClick={() => setVisible(!visible)}
              aria-label={visible ? "Скрыть" : "Показать"}
              className="absolute inset-y-0 right-0 grid w-12 place-items-center text-muted"
            >
              {visible ? <EyeOff className="size-4" /> : <Eye className="size-4" />}
            </button>
          </div>
          <Button type="submit" look="solid" className="h-12" disabled={!typed.trim()}>
            Готово
          </Button>
        </div>
      </FieldShell>
    </form>
  );
}
