"use client";

import { MessageCircle, Moon, PartyPopper, Plug, RefreshCw, Volume2 } from "lucide-react";
import { create } from "zustand";

import { run, toggleSound, useStore } from "@/lib/store";

import { setFireworks } from "../twin/fireworks";

export const useMessageSheet = create(() => ({ open: false }));
export const openMessage = () => useMessageSheet.setState({ open: true });

export interface Action {
  id: string;
  name: string;
  words: string;
  icon: typeof Moon;
  do: () => void;
}

export async function fireworks(on: boolean) {
  if (await run("fireworks", { on })) setFireworks(on);
}

export const ACTIONS: Action[] = [
  {
    id: "screen",
    name: "Включить или выключить экран",
    words: "дисплей свет",
    icon: Moon,
    do: () => void run("screen", { on: useStore.getState().state.screen?.on === false }),
  },
  {
    id: "plug",
    name: "Переключить розетку",
    words: "питание",
    icon: Plug,
    do: () => void run("plug", { on: !useStore.getState().state.plug?.on }),
  },
  { id: "message", name: "Отправить сообщение на экран", words: "текст", icon: MessageCircle, do: openMessage },
  {
    id: "sound",
    name: "Проверить звук тревоги",
    words: "громкость",
    icon: Volume2,
    do: () => void toggleSound("alert", { kind: "alert" }),
  },
  {
    id: "fireworks",
    name: "Запустить фейерверк",
    words: "новый год салют",
    icon: PartyPopper,
    do: () => void fireworks(true),
  },
  {
    id: "update",
    name: "Проверить обновления",
    words: "версия",
    icon: RefreshCw,
    do: () => void run("update_check", {}, "Проверяем обновления"),
  },
];
