import type { Metadata } from "next";

import { HistoryPage } from "@/components/pages/history";

export const metadata: Metadata = { title: "История" };

export default function Page() {
  return <HistoryPage />;
}
