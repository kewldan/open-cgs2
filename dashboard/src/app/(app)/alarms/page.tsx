import type { Metadata } from "next";

import { AlarmsPage } from "@/components/pages/alarms";

export const metadata: Metadata = { title: "Будильники" };

export default function Page() {
  return <AlarmsPage />;
}
