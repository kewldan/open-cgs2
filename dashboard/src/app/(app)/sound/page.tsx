import type { Metadata } from "next";

import { SoundPage } from "@/components/pages/sound";

export const metadata: Metadata = { title: "Звук и воздух" };

export default function Page() {
  return <SoundPage />;
}
