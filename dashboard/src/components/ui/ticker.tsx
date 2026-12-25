"use client";

import { cx } from "./cx";

const DIGITS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

/** A number whose digits roll to their new places. */
export function Ticker({ text, className }: { text: string; className?: string }) {
  const chars = Array.from(text);
  return (
    <span className={cx("inline-flex tabular", className)}>
      <span className="sr-only">{text}</span>
      <span aria-hidden className="inline-flex overflow-hidden leading-none">
        {chars.map((c, i) => {
          // Counted from the right, so that 999 → 1000 keeps its columns.
          const key = chars.length - i;
          if (c < "0" || c > "9")
            return (
              <span key={`${key}${c}`} className="whitespace-pre">
                {c}
              </span>
            );
          return (
            <span key={key} className="relative inline-block">
              <span className="invisible">0</span>
              <span
                className="absolute inset-x-0 top-0 flex flex-col transition-transform duration-700 ease-glide"
                style={{ transform: `translateY(${-Number(c) * 10}%)` }}
              >
                {DIGITS.map((d) => (
                  <span key={d} className="block">
                    {d}
                  </span>
                ))}
              </span>
            </span>
          );
        })}
      </span>
    </span>
  );
}
