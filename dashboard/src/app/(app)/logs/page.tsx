import type { Metadata } from "next";

import { LogsPage } from "@/components/pages/logs";

export const metadata: Metadata = { title: "Логи" };

export default function Page() {
  return <LogsPage />;
}
