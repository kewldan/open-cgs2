import type { Metadata } from "next";

import { ActivityPage } from "@/components/pages/activity";

export const metadata: Metadata = { title: "События" };

export default function Page() {
  return <ActivityPage />;
}
