"use client";

import { MessageCircle, Send } from "lucide-react";
import { useState } from "react";

import { duration } from "@/lib/format";
import { useOnline } from "@/lib/hooks-store";

import { Twin } from "../twin/twin";
import { Button, OpButton } from "../ui/button";
import { Segmented } from "../ui/controls";
import { Sheet } from "../ui/overlay";
import { useMessageSheet } from "./actions";

const READY = ["Обед!", "Пора спать", "Проветри, пожалуйста", "Скоро буду"];
const close = () => useMessageSheet.setState({ open: false });

export function MessageSheet() {
  const { open } = useMessageSheet();
  const online = useOnline();
  const [text, setText] = useState("");
  const [seconds, setSeconds] = useState(15);
  const left = 200 - text.length;
  return (
    <Sheet
      open={open}
      onClose={close}
      title="Сообщение на экран"
      footer={
        <OpButton
          op="message"
          args={{ text: text.trim(), seconds }}
          done="Сообщение на экране"
          disabled={!text.trim() || left < 0}
          look="solid"
          size="l"
          className="flex-1"
          after={() => {
            setText("");
            close();
          }}
        >
          <Send className="size-4" /> Показать
        </OpButton>
      }
    >
      <div className="mx-auto mb-5 w-44 sm:w-56 short:hidden">
        <Twin
          shared={false}
          on
          island={{ kind: "message", title: text || "Ваше сообщение", color: "#5fdcff", icon: <MessageCircle /> }}
          expanded
        />
      </div>
      <label htmlFor="message" className="mb-1.5 block text-[14px] text-soft">
        Текст
      </label>
      <textarea
        id="message"
        rows={3}
        maxLength={200}
        value={text}
        onChange={(e) => setText(e.target.value)}
        className="w-full resize-none rounded-2xl bg-panel-2 px-4 py-3 outline-none focus:shadow-[inset_0_0_0_2px_var(--ice)]"
      />
      <p className="mt-1 text-right text-[13px] text-muted">{left}</p>
      <div className="mb-6 flex flex-wrap gap-2">
        {READY.map((r) => (
          <Button key={r} size="s" onClick={() => setText(r)}>
            {r}
          </Button>
        ))}
      </div>
      <p className="mb-2 text-[14px] text-soft">Сколько показывать</p>
      <Segmented
        label="Сколько показывать"
        value={seconds}
        onChange={setSeconds}
        options={[15, 60, 300, 600].map((s) => ({ value: s, name: s < 60 ? `${s} с` : duration(s / 60) }))}
      />
      <p className="mt-4 text-[14px] text-muted">
        {online
          ? "Экран включится, даже если был погашен."
          : "Устройство не в сети: сообщение можно будет отправить, когда оно вернётся."}
      </p>
    </Sheet>
  );
}
