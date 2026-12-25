import type { Metadata } from "next";

import { PlugPage } from "@/components/pages/plug";

export const metadata: Metadata = { title: "Розетка" };

export default function Page() {
  return <PlugPage />;
}
