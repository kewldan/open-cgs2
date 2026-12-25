"use client";

import { Pause, Plug, SkipBack, SkipForward } from "lucide-react";

import type { PageId } from "@/lib/docs";
import { num } from "@/lib/format";
import { useDoc, useStore } from "@/lib/store";

import { Spark } from "../charts/line-chart";
import { Equalizer, u } from "./twin";

// Sketches of the device's own pages: what stands where, without made-up numbers.

const Bar = ({ w, h = 20, o = 0.22 }: { w: number; h?: number; o?: number }) => (
  <span className="block rounded-full bg-white" style={{ width: u(w), height: u(h), opacity: o }} />
);
const wave = (seed: number) =>
  Array.from({ length: 24 }, (_, i) => Math.sin(i / 2.7 + seed) + Math.sin(i / 1.3 + seed * 2) * 0.4 + (i / 24) * seed);

function Rows({ items }: { items: { id: string; name: string }[] }) {
  const [first, ...rest] = items;
  return (
    <div className="flex size-full flex-col" style={{ padding: u(40), gap: u(18) }}>
      {first && (
        <div className="flex flex-1 flex-col justify-between rounded-[7%] bg-[#242427]" style={{ padding: u(34) }}>
          <div className="flex items-center justify-between">
            <span>
              <span className="block num font-semibold" style={{ fontSize: u(76), lineHeight: 1 }}>
                {first.id}
              </span>
              <span className="text-white/50" style={{ fontSize: u(26) }}>
                {first.name}
              </span>
            </span>
            <Bar w={170} h={34} />
          </div>
          <span className="block" style={{ height: u(120) }}>
            <Spark values={wave(1)} color="#35d97c" className="size-full" />
          </span>
        </div>
      )}
      <div className="grid grid-cols-2" style={{ gap: u(18) }}>
        {rest.slice(0, 4).map((c, i) => (
          <div
            key={c.id}
            className="flex items-center justify-between rounded-[12%/20%] bg-[#242427]"
            style={{ padding: u(24), height: u(112) }}
          >
            <span className="num font-semibold" style={{ fontSize: u(44) }}>
              {c.id}
            </span>
            <span style={{ width: u(110), height: u(46) }}>
              <Spark values={wave(i + 2)} color={i % 2 ? "#ff5252" : "#35d97c"} className="size-full" />
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

function PlugFace() {
  const plug = useStore((s) => s.state.plug);
  return (
    <div className="flex size-full flex-col items-center justify-center" style={{ gap: u(40) }}>
      <span
        className="grid place-items-center rounded-full"
        style={{
          width: u(330),
          height: u(330),
          background: plug?.on ? "#35d97c" : "#2a2a2d",
          color: plug?.on ? "#001a0b" : "#fff",
        }}
      >
        <Plug style={{ width: u(120), height: u(120) }} />
      </span>
      <span className="num font-semibold" style={{ fontSize: u(64) }}>
        {plug?.paired ? `${num(plug.watts, 1)} Вт` : "Не подключена"}
      </span>
    </div>
  );
}

export function PageFace({ id }: { id: PageId }) {
  const market = useDoc("market");
  const github = useDoc("github");
  switch (id) {
    case "crypto":
      return <Rows items={market.coins.map((c) => ({ id: c.symbol, name: c.name }))} />;
    case "rates":
      return <Rows items={market.currencies.map((c) => ({ id: c.code, name: c.name }))} />;
    case "plug":
      return <PlugFace />;
    case "spotify":
      return (
        <div className="flex size-full flex-col items-center justify-center" style={{ gap: u(34) }}>
          <span
            className="grid place-items-center rounded-[12%] bg-[linear-gradient(140deg,#1ed760,#0b5d2b)]"
            style={{ width: u(330), height: u(330) }}
          >
            <Equalizer color="#fff" />
          </span>
          <Bar w={300} h={28} o={0.8} />
          <Bar w={190} />
          <span className="flex items-center [&_svg]:size-full" style={{ gap: u(60) }}>
            {[SkipBack, Pause, SkipForward].map((Icon, i) => (
              <span key={i} style={{ width: u(54), height: u(54) }}>
                <Icon fill="currentColor" />
              </span>
            ))}
          </span>
        </div>
      );
    case "github":
      return (
        <div className="flex size-full flex-col justify-center" style={{ padding: u(44), gap: u(40) }}>
          <span className="truncate font-medium" style={{ fontSize: u(44) }}>
            {github.user || "github.com"}
          </span>
          <div className="grid grid-flow-col grid-rows-7" style={{ gap: u(9) }}>
            {Array.from({ length: 105 }, (_, i) => (
              <span
                key={i}
                className="aspect-square rounded-[22%]"
                style={{ background: "#35d97c", opacity: [0.1, 0.1, 0.3, 0.55, 0.95][(i * 7 + (i % 5) * 3) % 5] }}
              />
            ))}
          </div>
          {(github.repos.length ? github.repos : ["", "", ""]).map((r, i) => (
            <span key={i} className="flex items-center" style={{ gap: u(20), fontSize: u(28) }}>
              <span className="rounded-full bg-[#35d97c]" style={{ width: u(20), height: u(20) }} />
              {r ? <span className="truncate">{r}</span> : <Bar w={300} />}
            </span>
          ))}
        </div>
      );
    case "omniflow":
      return (
        <div className="flex size-full flex-col justify-center" style={{ padding: u(48), gap: u(30) }}>
          <span className="font-medium" style={{ fontSize: u(48) }}>
            Omniflow
          </span>
          {[320, 240, 380, 200].map((w, i) => (
            <span key={w} className="flex items-center justify-between">
              <Bar w={w} h={26} />
              <span
                className="rounded-full"
                style={{ width: u(26), height: u(26), background: i === 2 ? "#ffd02e" : "#35d97c" }}
              />
            </span>
          ))}
          <span className="block" style={{ height: u(130) }}>
            <Spark values={wave(3)} color="#5fdcff" className="size-full" />
          </span>
        </div>
      );
  }
}
