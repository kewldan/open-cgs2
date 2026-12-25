import {
  Activity,
  AlarmClock,
  ChartSpline,
  Cpu,
  Gauge,
  LayoutGrid,
  Monitor,
  Plug,
  Puzzle,
  ScrollText,
  Volume2,
  Wifi,
} from "lucide-react";

export interface NavItem {
  href: string;
  name: string;
  /** For the narrow bars. */
  short?: string;
  icon: typeof Gauge;
  words: string;
}

export const NAV: NavItem[][] = [
  [
    { href: "/", name: "Обзор", icon: Gauge, words: "главная воздух co2 температура" },
    { href: "/history/", name: "История", icon: ChartSpline, words: "графики тренды" },
  ],
  [
    { href: "/alarms/", name: "Будильники", short: "Будильник", icon: AlarmClock, words: "будильник утро" },
    { href: "/plug/", name: "Розетка", icon: Plug, words: "matter ватты питание" },
    { href: "/screen/", name: "Экран", icon: Monitor, words: "яркость ночь подсветка" },
    { href: "/sound/", name: "Звук и воздух", short: "Звук", icon: Volume2, words: "громкость проветривание co2 окно" },
    {
      href: "/pages/",
      name: "Страницы и остров",
      short: "Страницы",
      icon: LayoutGrid,
      words: "остров порядок часы батарея",
    },
  ],
  [
    {
      href: "/integrations/",
      name: "Интеграции",
      short: "Сервисы",
      icon: Puzzle,
      words: "spotify github mqtt home assistant курсы криптовалюта портфель погода город запросы omniflow",
    },
    { href: "/network/", name: "Сеть", icon: Wifi, words: "wi-fi вайфай" },
    {
      href: "/device/",
      name: "Устройство",
      short: "Система",
      icon: Cpu,
      words: "калибровка обновление время перезагрузка имя",
    },
  ],
  [
    { href: "/logs/", name: "Логи", icon: ScrollText, words: "журнал ошибки" },
    { href: "/activity/", name: "События", icon: Activity, words: "лента активность история изменений" },
  ],
];
export const ALL = NAV.flat();
export const PRIMARY = ["/", "/history/", "/alarms/", "/plug/"].map((h) => ALL.find((n) => n.href === h)!);

export const isActive = (path: string, href: string) =>
  href === "/" ? path === "/" : path.startsWith(href.replace(/\/$/, ""));
