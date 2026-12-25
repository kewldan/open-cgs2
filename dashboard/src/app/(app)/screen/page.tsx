import type { Metadata } from "next";

import { ScreenPage } from "@/components/pages/screen";

export const metadata: Metadata = { title: "Экран" };

export default function Page() {
  return <ScreenPage />;
}
