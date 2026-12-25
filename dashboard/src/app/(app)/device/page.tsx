import type { Metadata } from "next";

import { DevicePage } from "@/components/pages/device";

export const metadata: Metadata = { title: "Устройство" };

export default function Page() {
  return <DevicePage />;
}
