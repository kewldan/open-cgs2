import type { Metadata } from "next";

import { PagesPage } from "@/components/pages/pages";

export const metadata: Metadata = { title: "Страницы и остров" };

export default function Page() {
  return <PagesPage />;
}
