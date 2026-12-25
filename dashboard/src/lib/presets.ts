import type { Coin, Currency } from "./docs";

const coin = (symbol: string, name: string): Coin => ({ symbol, pair: `${symbol}USDT`, name });
export const COINS = [
  coin("BTC", "Bitcoin"),
  coin("ETH", "Ethereum"),
  coin("SOL", "Solana"),
  coin("TON", "Toncoin"),
  coin("BNB", "BNB"),
  coin("XRP", "XRP"),
  coin("DOGE", "Dogecoin"),
  coin("ADA", "Cardano"),
  coin("TRX", "TRON"),
  coin("AVAX", "Avalanche"),
  coin("LINK", "Chainlink"),
  coin("DOT", "Polkadot"),
  coin("LTC", "Litecoin"),
  coin("SUI", "Sui"),
  coin("NEAR", "NEAR"),
  coin("ATOM", "Cosmos"),
];

// The name is shown on the device, which speaks English; the note is for here.
export const CURRENCIES: (Currency & { note: string })[] = [
  ["USD", "US Dollar", "Доллар США"],
  ["EUR", "Euro", "Евро"],
  ["CNY", "Chinese Yuan", "Китайский юань"],
  ["GBP", "British Pound", "Фунт стерлингов"],
  ["JPY", "Japanese Yen", "Японская иена"],
  ["CHF", "Swiss Franc", "Швейцарский франк"],
  ["TRY", "Turkish Lira", "Турецкая лира"],
  ["KZT", "Kazakhstani Tenge", "Казахстанский тенге"],
  ["BYN", "Belarusian Ruble", "Белорусский рубль"],
  ["GEL", "Georgian Lari", "Грузинский лари"],
  ["AMD", "Armenian Dram", "Армянский драм"],
  ["AZN", "Azerbaijani Manat", "Азербайджанский манат"],
  ["UZS", "Uzbekistani Som", "Узбекский сум"],
  ["KGS", "Kyrgyzstani Som", "Киргизский сом"],
  ["AED", "UAE Dirham", "Дирхам ОАЭ"],
  ["THB", "Thai Baht", "Таиландский бат"],
  ["INR", "Indian Rupee", "Индийская рупия"],
  ["KRW", "South Korean Won", "Вона Республики Корея"],
  ["HKD", "Hong Kong Dollar", "Гонконгский доллар"],
  ["SGD", "Singapore Dollar", "Сингапурский доллар"],
  ["CAD", "Canadian Dollar", "Канадский доллар"],
  ["AUD", "Australian Dollar", "Австралийский доллар"],
  ["PLN", "Polish Zloty", "Польский злотый"],
  ["CZK", "Czech Koruna", "Чешская крона"],
  ["SEK", "Swedish Krona", "Шведская крона"],
  ["NOK", "Norwegian Krone", "Норвежская крона"],
  ["DKK", "Danish Krone", "Датская крона"],
  ["HUF", "Hungarian Forint", "Венгерский форинт"],
  ["RSD", "Serbian Dinar", "Сербский динар"],
  ["ILS", "Israeli Shekel", "Израильский шекель"],
  ["VND", "Vietnamese Dong", "Вьетнамский донг"],
  ["BRL", "Brazilian Real", "Бразильский реал"],
].map(([code, name, note]) => ({ code: code!, name: name!, note: note! }));

/** What the device's own pages read. */
export const REQUESTS: { name: string; note: string }[] = [
  { name: "omniflow_ready", note: "Omniflow: жив ли сервис, /readyz" },
  { name: "omniflow_health", note: "Omniflow: зависимости, нужен токен" },
  { name: "omniflow_dashboard", note: "Omniflow: выручка и заказы, нужен токен" },
  { name: "remnawave", note: "Remnawave: кто в сети, /api/system/stats" },
];
