import type { Metadata, Viewport } from "next";
import { Golos_Text, Sofia_Sans_Extra_Condensed } from "next/font/google";

import { Providers } from "@/components/providers";
import { THEME_SCRIPT } from "@/lib/theme";
import "./globals.css";

const text = Golos_Text({ subsets: ["latin", "cyrillic"], variable: "--font-text", display: "swap" });
const digits = Sofia_Sans_Extra_Condensed({
  subsets: ["latin", "cyrillic"],
  variable: "--font-digits",
  display: "swap",
});

export const metadata: Metadata = {
  title: { default: "Обзор · CGS2", template: "%s · CGS2" },
  description: "Панель управления монитором воздуха",
  robots: { index: false, follow: false },
  appleWebApp: { capable: true, title: "CGS2", statusBarStyle: "black-translucent" },
  formatDetection: { telephone: false },
};
export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  interactiveWidget: "resizes-content",
  themeColor: "#000000",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="ru" className={`${text.variable} ${digits.variable}`} data-theme="dark" suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME_SCRIPT }} />
      </head>
      <body>
        <Providers>{children}</Providers>
      </body>
    </html>
  );
}
