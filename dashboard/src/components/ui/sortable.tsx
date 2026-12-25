"use client";

import { Accessibility } from "@dnd-kit/dom";
import { move } from "@dnd-kit/helpers";
import { DragDropProvider } from "@dnd-kit/react";
import { useSortable } from "@dnd-kit/react/sortable";
import { GripVertical } from "lucide-react";

import { cx } from "./cx";

const announce = Accessibility.configure({
  screenReaderInstructions: { draggable: "Пробел берёт элемент, стрелки двигают, пробел отпускает, Escape отменяет." },
  announcements: {
    dragstart: () => "Элемент взят",
    dragover: () => "Элемент переставлен",
    dragend: () => "Элемент отпущен",
  },
});

/** A list put in order by dragging the handles, or from the keyboard. */
export function Sortable<T extends { id: string }>({
  items,
  onChange,
  children,
  label,
}: {
  items: T[];
  onChange: (items: T[]) => void;
  children: (item: T, index: number) => React.ReactNode;
  label: string;
}) {
  return (
    <DragDropProvider
      plugins={(defaults) => [...defaults.filter((p) => p !== Accessibility), announce]}
      onDragEnd={(e) => {
        if (e.canceled) return;
        const next = move(items, e);
        if (next.some((x, i) => x.id !== items[i]?.id)) onChange(next);
      }}
    >
      <ul aria-label={label}>
        {items.map((item, i) => (
          <SortableRow key={item.id} id={item.id} index={i}>
            {children(item, i)}
          </SortableRow>
        ))}
      </ul>
    </DragDropProvider>
  );
}

function SortableRow({ id, index, children }: { id: string; index: number; children: React.ReactNode }) {
  const { ref, handleRef, isDragging } = useSortable({ id, index });
  return (
    <li
      ref={ref}
      className={cx(
        "flex items-center gap-1 rounded-2xl border-b border-line transition-[background-color,box-shadow] duration-200",
        isDragging && "z-10 border-transparent bg-pop shadow-[0_14px_40px_rgb(0_0_0/0.45),inset_0_0_0_1px_var(--line)]",
      )}
    >
      <button
        ref={handleRef}
        type="button"
        aria-label="Переставить"
        className="-ml-2 grid size-11 shrink-0 cursor-grab touch-none place-items-center rounded-full text-muted active:cursor-grabbing"
      >
        <GripVertical className="size-5" aria-hidden />
      </button>
      <div className="min-w-0 flex-1">{children}</div>
    </li>
  );
}
