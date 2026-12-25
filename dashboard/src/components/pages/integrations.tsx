"use client";

import {
  Coins,
  Copy,
  ExternalLink,
  GitBranch,
  House,
  Landmark,
  MapPin,
  Music,
  PieChart,
  Plus,
  Search,
  Send,
  Trash2,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useState } from "react";
import { toast } from "sonner";

import { BASE } from "@/lib/api";
import { FETCH_NAME, type FetchRequest, HEADER_NAME, type Mqtt, MQTT_DEFAULT, REPO, urlIssue } from "@/lib/docs";
import { count, num } from "@/lib/format";
import { COINS, CURRENCIES, REQUESTS } from "@/lib/presets";
import { type Secret, secretState } from "@/lib/secrets";
import { editDoc, editWithUndo, useDoc, useStore } from "@/lib/store";
import { setParam, useParam } from "@/lib/use-url";

import { Button, IconButton } from "../ui/button";
import { Select, Stepper, Switch } from "../ui/controls";
import { inputLook, NumberField, SecretField, TextField } from "../ui/field";
import { PageTitle, Reveal, Row, Section } from "../ui/layout";
import { Sheet } from "../ui/overlay";
import { Sortable } from "../ui/sortable";

export function IntegrationsPage() {
  const asked = useParam("open");
  const spotify = useParam("spotify");
  const [picked, setPicked] = useState<string | null | undefined>(undefined);
  const open = picked === undefined ? (spotify ? "spotify" : asked) : picked;
  useEffect(() => {
    if (!spotify) return;
    // After the first paint, when there is somewhere to show it.
    const t = setTimeout(() => {
      if (spotify === "ok") toast.success("Spotify подключён", { id: "spotify" });
      else
        toast.error("Spotify не подключился", {
          id: "spotify",
          description: "Проверьте Client ID, секрет и адрес возврата, затем войдите ещё раз.",
        });
      setPicked("spotify");
      setParam("spotify", null);
    }, 300);
    return () => clearTimeout(t);
  }, [spotify]);
  // A link to a section shows it, once it has unfolded.
  const target = spotify ? "spotify" : asked;
  useEffect(() => {
    if (!target) return;
    const t = setTimeout(
      () => document.getElementById(target)?.scrollIntoView({ behavior: "smooth", block: "start" }),
      480,
    );
    return () => clearTimeout(t);
  }, [target]);
  const section = (id: string) => ({ id, open: open === id, onToggle: () => setPicked(open === id ? null : id) });

  const market = useDoc("market");
  const portfolio = useDoc("portfolio");
  const location = useDoc("location");
  const github = useDoc("github");
  const music = useDoc("spotify");
  const requests = useDoc("fetch");
  const { mqtt } = useDoc("config");
  const n = Object.keys(requests).length;
  const p = Object.keys(portfolio);
  return (
    <>
      <PageTitle>Интеграции</PageTitle>
      <div className="grid items-start gap-x-10 border-t border-line @3xl:grid-cols-2">
        <div>
          <Section
            {...section("home")}
            i={1}
            icon={<House className="size-5" />}
            title="Home Assistant"
            docs={["config"]}
            summary={mqtt ? `${mqtt.host}, каждые ${mqtt.interval} с` : "Не подключён"}
          >
            <MqttEditor />
          </Section>
          <Section
            {...section("spotify")}
            i={2}
            icon={<Music className="size-5" />}
            title="Spotify"
            docs={["spotify"]}
            summary={secretState(music.refresh_token) !== "unset" ? "Подключён" : "Не подключён"}
          >
            <SpotifyEditor />
          </Section>
          <Section
            {...section("github")}
            i={3}
            icon={<GitBranch className="size-5" />}
            title="GitHub"
            docs={["github"]}
            summary={github.user || "Не настроен"}
          >
            <GithubEditor />
          </Section>
          <Section
            {...section("location")}
            i={4}
            icon={<MapPin className="size-5" />}
            title="Погода"
            docs={["location"]}
            summary={location.city}
          >
            <LocationEditor />
          </Section>
        </div>
        <div>
          <Section
            {...section("coins")}
            i={5}
            icon={<Coins className="size-5" />}
            title="Криптовалюты"
            docs={["market"]}
            summary={market.coins.map((c) => c.symbol).join(", ")}
          >
            <CoinsEditor />
          </Section>
          <Section
            {...section("portfolio")}
            i={6}
            icon={<PieChart className="size-5" />}
            title="Портфель"
            docs={["portfolio"]}
            summary={p.length ? p.join(", ") : "Пуст"}
          >
            <PortfolioEditor />
          </Section>
          <Section
            {...section("rates")}
            i={7}
            icon={<Landmark className="size-5" />}
            title="Курсы валют"
            docs={["market"]}
            summary={market.currencies.map((c) => c.code).join(", ")}
          >
            <CurrenciesEditor />
          </Section>
          <Section
            {...section("fetch")}
            i={8}
            icon={<Send className="size-5" />}
            title="Запросы и Omniflow"
            docs={["fetch"]}
            summary={n ? count(n, "запрос", "запроса", "запросов") : "Нет запросов"}
          >
            <FetchEditor />
          </Section>
        </div>
      </div>
    </>
  );
}

const fields = "grid gap-x-4 gap-y-5 @md:grid-cols-2";
const lead = "mb-5 max-w-[60ch] text-[14.5px] text-soft";

function MqttEditor() {
  const { mqtt } = useDoc("config");
  const [fresh, setFresh] = useState<Mqtt | null>(null);
  const shown = mqtt ?? fresh;
  // A new broker is kept here until it has an address; without one there is nothing to save.
  const set = (x: Partial<Mqtt>) =>
    mqtt
      ? editDoc("config", (d) => ({ ...d, mqtt: { ...(d.mqtt ?? MQTT_DEFAULT), ...x } }))
      : setFresh((f) => ({ ...(f ?? MQTT_DEFAULT), ...x }));
  const toggle = (on: boolean) => {
    if (on) setFresh(MQTT_DEFAULT);
    else if (mqtt) editWithUndo("config", "Home Assistant отключён", (d) => ({ ...d, mqtt: null }), true);
    if (!on) setFresh(null);
  };
  return (
    <>
      <p className={lead}>Показания уходят в Home Assistant через MQTT, датчики появляются там сами.</p>
      <Row title="Отправлять показания">
        <Switch label="Отправлять показания" checked={!!shown} onChange={toggle} />
      </Row>
      <Reveal open={!!shown}>
        {shown && (
          <>
            <div className={`${fields} pt-3`}>
              <TextField
                label="Адрес брокера"
                value={shown.host}
                placeholder="homeassistant.local"
                onChange={(host) => set({ host: host.trim() })}
                {...(mqtt ? { check: (s: string) => (s.trim() ? null : "Без адреса не подключиться") } : {})}
              />
              <NumberField label="Порт" value={shown.port} min={1} max={65535} onChange={(port) => set({ port })} />
              <TextField label="Пользователь" value={shown.username} onChange={(username) => set({ username })} />
              <SecretField label="Пароль" value={shown.password} onChange={(password) => set({ password })} />
              <TextField
                label="Префикс обнаружения"
                value={shown.discovery_prefix}
                onChange={(discovery_prefix) => set({ discovery_prefix })}
                check={(s) => (s.trim() ? null : "Обычно homeassistant")}
              />
              <div>
                <p className="mb-1.5 text-[14px] text-soft">Как часто</p>
                <Stepper
                  label="Как часто"
                  value={shown.interval}
                  min={5}
                  max={600}
                  step={5}
                  onChange={(interval) => set({ interval })}
                  text={(v) => `${v} с`}
                />
              </div>
            </div>
            <Row title="Шифровать (TLS)" note="Порт обычно 8883">
              <Switch
                label="Шифровать"
                checked={shown.tls}
                onChange={(tls) =>
                  set({ tls, ...(shown.port === (tls ? 1883 : 8883) ? { port: tls ? 8883 : 1883 } : {}) })
                }
              />
            </Row>
            <Reveal open={shown.tls}>
              <TextField
                label="Сертификат своего центра"
                hint="Путь к файлу PEM на устройстве. Для обычных сертификатов не нужен."
                value={shown.ca}
                placeholder="/userdata/open-cgs2/ca.pem"
                onChange={(ca) => set({ ca })}
              />
            </Reveal>
            {!mqtt && (
              <Button
                look="solid"
                className="mt-5"
                disabled={!shown.host.trim()}
                onClick={() => {
                  editDoc("config", (d) => ({ ...d, mqtt: shown }));
                  setFresh(null);
                }}
              >
                Подключить
              </Button>
            )}
          </>
        )}
      </Reveal>
    </>
  );
}

function SpotifyEditor() {
  const doc = useDoc("spotify");
  const saved = useStore((s) => !s.slots.spotify?.draft);
  const set = (x: Partial<typeof doc>) => editDoc("spotify", (d) => ({ ...d, ...x }));
  const ready = !!doc.client_id && secretState(doc.client_secret) !== "unset" && saved;
  const linked = secretState(doc.refresh_token) !== "unset";
  const callback = `${window.location.origin}${BASE}/api/spotify/callback`;
  return (
    <>
      <ol className="mb-5 max-w-[60ch] list-decimal space-y-1.5 pl-5 text-[14.5px] text-soft marker:text-muted">
        <li>
          Создайте приложение на{" "}
          <a
            className="text-fg underline decoration-line underline-offset-4"
            href="https://developer.spotify.com/dashboard"
            target="_blank"
            rel="noreferrer"
          >
            developer.spotify.com
          </a>
          .
        </li>
        <li>
          Добавьте в нём Redirect URI:
          <span className="mt-1.5 flex items-center gap-1 rounded-2xl bg-panel-2 py-0.5 pr-0.5 pl-4 text-fg">
            <code className="min-w-0 flex-1 truncate font-sans text-[14px]" title={callback}>
              {callback}
            </code>
            <IconButton
              label="Скопировать адрес"
              onClick={() =>
                void navigator.clipboard.writeText(callback).then(
                  () => toast.success("Скопировано"),
                  () => toast.error("Браузер не дал скопировать"),
                )
              }
            >
              <Copy className="size-4" />
            </IconButton>
          </span>
        </li>
        <li>Перенесите сюда Client ID и секрет и войдите. Переключать треки можно с Premium.</li>
      </ol>
      <div className={fields}>
        <TextField label="Client ID" value={doc.client_id} onChange={(v) => set({ client_id: v.trim() })} />
        <SecretField
          label="Client secret"
          value={doc.client_secret}
          onChange={(client_secret) => set({ client_secret })}
        />
      </div>
      <div className="mt-5 flex flex-wrap items-center gap-2">
        {ready ? (
          <a
            href={`${BASE}/api/spotify/login`}
            className="inline-flex h-11 press items-center gap-2 rounded-full bg-[#1ed760] px-5 font-medium text-black"
          >
            <ExternalLink className="size-4" /> {linked ? "Войти заново" : "Войти через Spotify"}
          </a>
        ) : (
          <Button disabled>
            <ExternalLink className="size-4" /> Войти через Spotify
          </Button>
        )}
        {linked && (
          <Button
            look="ghost"
            onClick={() => editWithUndo("spotify", "Spotify отключён", (d) => ({ ...d, refresh_token: "" }), true)}
          >
            Отключить
          </Button>
        )}
      </div>
    </>
  );
}

function GithubEditor() {
  const doc = useDoc("github");
  const set = (x: Partial<typeof doc>) => editDoc("github", (d) => ({ ...d, ...x }));
  const [repo, setRepo] = useState("");
  const bad = repo !== "" && !REPO.test(repo.trim());
  const add = () => {
    if (!REPO.test(repo.trim())) return;
    set({ repos: [...new Set([...doc.repos, repo.trim()])] });
    setRepo("");
  };
  return (
    <>
      <p className={lead}>Пятнадцать недель вклада и последние проверки трёх репозиториев.</p>
      <div className={fields}>
        <TextField
          label="Пользователь"
          value={doc.user}
          placeholder="octocat"
          onChange={(v) => set({ user: v.trim() })}
          check={(s) => (/^[A-Za-z0-9-]*$/.test(s.trim()) ? null : "Латиница, цифры и дефис")}
        />
        <SecretField
          label="Токен"
          value={doc.token}
          onChange={(token) => set({ token })}
          hint="Учитывает закрытую работу и обновляет страницу каждые 2 минуты."
        />
      </div>
      <p className="mt-6 mb-1 text-[14px] text-soft">Репозитории, до трёх</p>
      <ul>
        <AnimatePresence initial={false}>
          {doc.repos.map((r) => (
            <motion.li
              key={r}
              layout
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              className="overflow-clip border-b border-line"
            >
              <span className="flex min-h-12 items-center">
                <span className="min-w-0 flex-1 truncate">{r}</span>
                <IconButton
                  label={`Убрать ${r}`}
                  onClick={() =>
                    editWithUndo("github", `${r} убран`, (d) => ({ ...d, repos: d.repos.filter((x) => x !== r) }))
                  }
                >
                  <X className="size-4" />
                </IconButton>
              </span>
            </motion.li>
          ))}
        </AnimatePresence>
      </ul>
      {doc.repos.length < 3 && (
        <form
          className="mt-3"
          onSubmit={(e) => {
            e.preventDefault();
            add();
          }}
        >
          <div className="flex gap-2">
            <input
              aria-label="Репозиторий"
              aria-invalid={bad || undefined}
              value={repo}
              onChange={(e) => setRepo(e.target.value)}
              placeholder="владелец/название"
              autoCapitalize="none"
              autoComplete="off"
              spellCheck={false}
              className={inputLook}
            />
            <Button type="submit" className="h-12" disabled={!repo || bad}>
              <Plus className="size-4" /> Добавить
            </Button>
          </div>
        </form>
      )}
    </>
  );
}

interface Place {
  id: number;
  name: string;
  country?: string;
  admin1?: string;
  latitude: number;
  longitude: number;
}

function LocationEditor() {
  const doc = useDoc("location");
  const id = useId();
  const set = (x: Partial<typeof doc>) => editDoc("location", (d) => ({ ...d, ...x }));
  const [query, setQuery] = useState("");
  const [answer, setAnswer] = useState<{ query: string; places: Place[]; error?: boolean } | null>(null);
  const q = query.trim();
  // The only request to someone else's server, and only for what is typed here.
  useEffect(() => {
    if (q.length < 2) return;
    const abort = new AbortController();
    const t = setTimeout(() => {
      fetch(
        `https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(q)}&count=6&language=ru&format=json`,
        { signal: abort.signal, referrerPolicy: "no-referrer", credentials: "omit" },
      )
        .then((r) => (r.ok ? r.json() : Promise.reject(new Error(String(r.status)))))
        .then((d: { results?: Place[] }) => setAnswer({ query: q, places: d.results ?? [] }))
        .catch(() => !abort.signal.aborted && setAnswer({ query: q, places: [], error: true }));
    }, 350);
    return () => {
      clearTimeout(t);
      abort.abort();
    };
  }, [q]);
  const found = q.length >= 2 ? answer : null;
  return (
    <>
      <p className={lead}>Погода на главном экране. Поиск идёт через Open-Meteo, пока вы печатаете.</p>
      <label htmlFor={id} className="mb-1.5 block text-[14px] text-soft">
        Найти город
      </label>
      <div className="relative">
        <Search
          className="pointer-events-none absolute top-1/2 left-4 size-[18px] -translate-y-1/2 text-muted"
          aria-hidden
        />
        <input
          id={id}
          type="search"
          autoComplete="off"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Например, Казань"
          className={`${inputLook} pl-11`}
        />
      </div>
      <Reveal open={q.length >= 2}>
        <ul className="pt-2" aria-live="polite">
          {!found && <li className="my-2 h-11 skeleton rounded-2xl" />}
          {found?.error && (
            <li className="px-2 py-3 text-danger">Поиск не отвечает. Координаты можно вписать вручную.</li>
          )}
          {found && !found.error && !found.places.length && (
            <li className="px-2 py-3 text-muted">Такого города не нашлось.</li>
          )}
          {found?.places.map((p, i) => (
            <li key={p.id} className="rise" style={{ "--i": i } as React.CSSProperties}>
              <button
                type="button"
                className="flex min-h-13 w-full items-center gap-3 rounded-2xl px-2 text-left hover:bg-panel-2"
                onClick={() => {
                  const before = doc.city;
                  editWithUndo("location", `${before} → ${p.name}`, (d) => ({
                    ...d,
                    city: p.name,
                    latitude: p.latitude,
                    longitude: p.longitude,
                  }));
                  setQuery("");
                }}
              >
                <MapPin className="size-[18px] shrink-0 text-muted" aria-hidden />
                <span className="min-w-0">
                  <span className="block truncate">{p.name}</span>
                  <span className="block truncate text-[13.5px] text-muted">
                    {[p.admin1, p.country].filter(Boolean).join(", ")}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      </Reveal>
      <div className={`${fields} mt-5`}>
        <div className="@md:col-span-2">
          <TextField
            label="Название на экране"
            value={doc.city}
            onChange={(city) => set({ city })}
            check={(s) => (s.trim() ? null : "Нужно название")}
          />
        </div>
        <NumberField
          decimals
          label="Широта"
          value={doc.latitude}
          min={-90}
          max={90}
          onChange={(latitude) => set({ latitude })}
        />
        <NumberField
          decimals
          label="Долгота"
          value={doc.longitude}
          min={-180}
          max={180}
          onChange={(longitude) => set({ longitude })}
        />
      </div>
    </>
  );
}

function Pick({
  label,
  options,
  onPick,
}: {
  label: string;
  options: { value: string; name: string }[];
  onPick: (value: string) => void;
}) {
  return (
    <Select
      label={label}
      filter
      value=""
      options={[{ value: "", name: label }, ...options]}
      onChange={(v) => v && onPick(v)}
      className="w-full max-w-80"
    />
  );
}

function CoinsEditor() {
  const { coins } = useDoc("market");
  const [own, setOwn] = useState("");
  const set = (next: typeof coins) => editDoc("market", (d) => ({ ...d, coins: next }));
  const symbol = own.trim().toUpperCase();
  const bad = symbol !== "" && (!/^[A-Z0-9]{2,12}$/.test(symbol) || coins.some((c) => c.symbol === symbol));
  return (
    <>
      <p className={lead}>От одной до шести. Первая показывается крупно, курсы берутся с Binance.</p>
      <Sortable
        label="Порядок монет"
        items={coins.map((c) => ({ ...c, id: c.symbol }))}
        onChange={(next) => set(next.map(({ id: _id, ...c }) => c))}
      >
        {(c, i) => (
          <div className="flex min-h-14 items-center gap-3">
            <span className={`w-16 num ${i === 0 ? "text-[30px]" : "text-[24px]"}`}>{c.symbol}</span>
            <span className="min-w-0 flex-1 truncate text-soft">{c.name}</span>
            <IconButton
              label={`Убрать ${c.name}`}
              disabled={coins.length === 1}
              onClick={() =>
                editWithUndo("market", `${c.name} убран`, (d) => ({
                  ...d,
                  coins: d.coins.filter((x) => x.symbol !== c.symbol),
                }))
              }
            >
              <X className="size-4" />
            </IconButton>
          </div>
        )}
      </Sortable>
      {coins.length < 6 && (
        <div className="mt-4 flex flex-wrap gap-2">
          <Pick
            label="Добавить монету"
            options={COINS.filter((c) => !coins.some((x) => x.symbol === c.symbol)).map((c) => ({
              value: c.symbol,
              name: `${c.symbol} · ${c.name}`,
            }))}
            onPick={(v) => set([...coins, COINS.find((c) => c.symbol === v)!])}
          />
          <form
            className="flex min-w-0 gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              if (symbol && !bad) {
                set([...coins, { symbol, pair: `${symbol}USDT`, name: symbol }]);
                setOwn("");
              }
            }}
          >
            <input
              aria-label="Другая монета"
              aria-invalid={bad || undefined}
              value={own}
              onChange={(e) => setOwn(e.target.value)}
              placeholder="Или тикер"
              autoComplete="off"
              className={`${inputLook} !h-11 !w-32`}
            />
            <IconButton type="submit" look="tonal" label="Добавить" disabled={!symbol || bad}>
              <Plus className="size-4" />
            </IconButton>
          </form>
        </div>
      )}
    </>
  );
}

function CurrenciesEditor() {
  const { currencies } = useDoc("market");
  const set = (next: typeof currencies) => editDoc("market", (d) => ({ ...d, currencies: next }));
  const note = (code: string, name: string) => CURRENCIES.find((c) => c.code === code)?.note ?? name;
  return (
    <>
      <p className={lead}>От одной до шести, по курсу Банка России. Первая показывается крупно.</p>
      <Sortable
        label="Порядок валют"
        items={currencies.map((c) => ({ ...c, id: c.code }))}
        onChange={(next) => set(next.map(({ id: _id, ...c }) => c))}
      >
        {(c, i) => (
          <div className="flex min-h-14 items-center gap-3">
            <span className={`w-16 num ${i === 0 ? "text-[30px]" : "text-[24px]"}`}>{c.code}</span>
            <span className="min-w-0 flex-1 truncate text-soft">{note(c.code, c.name)}</span>
            <IconButton
              label={`Убрать ${c.code}`}
              disabled={currencies.length === 1}
              onClick={() =>
                editWithUndo("market", `${c.code} убран`, (d) => ({
                  ...d,
                  currencies: d.currencies.filter((x) => x.code !== c.code),
                }))
              }
            >
              <X className="size-4" />
            </IconButton>
          </div>
        )}
      </Sortable>
      {currencies.length < 6 && (
        <div className="mt-4">
          <Pick
            label="Добавить валюту"
            options={CURRENCIES.filter((c) => !currencies.some((x) => x.code === c.code)).map((c) => ({
              value: c.code,
              name: `${c.code} · ${c.note}`,
            }))}
            onPick={(v) => {
              const { code, name } = CURRENCIES.find((c) => c.code === v)!;
              set([...currencies, { code, name }]);
            }}
          />
        </div>
      )}
    </>
  );
}

function PortfolioEditor() {
  const doc = useDoc("portfolio");
  const { coins } = useDoc("market");
  const list = Object.entries(doc);
  const names = [...new Set([...coins.map((c) => c.symbol), ...COINS.map((c) => c.symbol)])].filter((s) => !doc[s]);
  return (
    <>
      <p className={lead}>
        Когда портфель не пуст, страница криптовалют показывает его стоимость, день и прибыль. Цена покупки в долларах
        необязательна.
      </p>
      <ul>
        <AnimatePresence initial={false}>
          {list.map(([symbol, p]) => (
            <motion.li
              key={symbol}
              layout
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: "auto" }}
              exit={{ opacity: 0, height: 0 }}
              className="overflow-clip border-b border-line"
            >
              <div className="grid grid-cols-[1fr_auto] items-center gap-x-3 gap-y-1 px-0.5 py-3 @md:grid-cols-[4.5rem_1fr_1fr_auto]">
                <span className="num text-[28px]">{symbol}</span>
                <div className="col-span-2 row-start-2 @md:col-span-1 @md:row-start-auto">
                  <NumberField
                    decimals
                    label="Количество"
                    value={p.amount}
                    min={0}
                    max={1e12}
                    onChange={(amount) => editDoc("portfolio", (d) => ({ ...d, [symbol]: { ...d[symbol], amount } }))}
                  />
                </div>
                <div className="col-span-2 @md:col-span-1">
                  <TextField
                    label="Потрачено, $"
                    inputMode="decimal"
                    placeholder="Не указано"
                    value={p.cost === undefined ? "" : num(p.cost, p.cost % 1 ? 2 : 0).replace(/\s/g, "")}
                    check={(s) => (s.trim() === "" || Number(s.replace(",", ".")) >= 0 ? null : "Нужно число")}
                    onChange={(s) =>
                      editDoc("portfolio", (d) => {
                        const { cost: _cost, ...rest } = d[symbol] ?? { amount: 0 };
                        return {
                          ...d,
                          [symbol]: s.trim() === "" ? rest : { ...rest, cost: Number(s.replace(",", ".")) },
                        };
                      })
                    }
                  />
                </div>
                <IconButton
                  label={`Убрать ${symbol}`}
                  className="col-start-2 row-start-1 @md:col-start-auto @md:row-start-auto @md:mt-6"
                  onClick={() =>
                    editWithUndo("portfolio", `${symbol} убран из портфеля`, (d) =>
                      Object.fromEntries(Object.entries(d).filter(([k]) => k !== symbol)),
                    )
                  }
                >
                  <Trash2 className="size-4" />
                </IconButton>
              </div>
            </motion.li>
          ))}
        </AnimatePresence>
      </ul>
      <div className="mt-4">
        <Pick
          label="Добавить монету"
          options={names.map((s) => ({ value: s, name: s }))}
          onPick={(s) => editDoc("portfolio", (d) => ({ ...d, [s]: { amount: 0 } }))}
        />
      </div>
    </>
  );
}

interface RequestDraft {
  was: string | null;
  name: string;
  url: string;
  every: number;
  headers: { id: number; name: string; value: Secret }[];
}

function FetchEditor() {
  const doc = useDoc("fetch");
  const [draft, setDraft] = useState<RequestDraft | null>(null);
  const [open, setOpen] = useState(false);
  const edit = (name: string | null, r?: FetchRequest, suggested = "") => {
    setDraft({
      was: name,
      name: name ?? suggested,
      url: r?.url ?? "https://",
      every: r?.every ?? 60,
      headers: Object.entries(r?.headers ?? {}).map(([n, value], id) => ({ id, name: n, value })),
    });
    setOpen(true);
  };
  const missing = REQUESTS.filter((r) => !doc[r.name]);
  return (
    <>
      <p className={lead}>
        Устройство само забирает эти адреса и отдаёт ответы своим страницам. Значения заголовков хранятся как секреты.
      </p>
      <ul>
        {Object.entries(doc)
          .sort(([a], [b]) => a.localeCompare(b))
          .map(([name, r]) => (
            <li key={name} className="flex items-center border-b border-line">
              <button
                type="button"
                onClick={() => edit(name, r)}
                className="min-h-16 min-w-0 flex-1 press rounded-xl py-2.5 text-left"
              >
                <span className="block truncate font-medium">{name}</span>
                <span className="block truncate text-[13.5px] text-muted">{r.url}</span>
                <span className="block text-[13.5px] text-muted">
                  каждые {r.every} с
                  {Object.keys(r.headers).length
                    ? `, ${count(Object.keys(r.headers).length, "заголовок", "заголовка", "заголовков")}`
                    : ""}
                </span>
              </button>
              <IconButton
                label={`Удалить ${name}`}
                onClick={() =>
                  editWithUndo(
                    "fetch",
                    `${name} удалён`,
                    (d) => Object.fromEntries(Object.entries(d).filter(([k]) => k !== name)),
                    true,
                  )
                }
              >
                <Trash2 className="size-4" />
              </IconButton>
            </li>
          ))}
      </ul>
      <div className="mt-4 flex flex-wrap gap-2">
        <Button onClick={() => edit(null)}>
          <Plus className="size-4" /> Свой запрос
        </Button>
        {missing.map((r) => (
          <Button key={r.name} look="ghost" title={r.note} onClick={() => edit(null, undefined, r.name)}>
            <Plus className="size-4" /> {r.name}
          </Button>
        ))}
      </div>
      <RequestSheet
        open={open}
        draft={draft}
        onChange={setDraft}
        onClose={() => setOpen(false)}
        taken={(n) => n !== draft?.was && n in doc}
      />
    </>
  );
}

function RequestSheet({
  open,
  draft,
  onChange,
  onClose,
  taken,
}: {
  open: boolean;
  draft: RequestDraft | null;
  onChange: (d: RequestDraft) => void;
  onClose: () => void;
  taken: (name: string) => boolean;
}) {
  if (!draft) return null;
  const set = (x: Partial<RequestDraft>) => onChange({ ...draft, ...x });
  const nameIssue = !FETCH_NAME.test(draft.name)
    ? "Латиница, цифры, дефис и подчёркивание"
    : taken(draft.name)
      ? "Такое имя уже есть"
      : null;
  const url = urlIssue(draft.url);
  const names = draft.headers.map((h) => h.name.toLowerCase());
  const headerIssue = (h: RequestDraft["headers"][number]) =>
    !HEADER_NAME.test(h.name)
      ? "Имя заголовка латиницей"
      : names.filter((n) => n === h.name.toLowerCase()).length > 1
        ? "Повторяется"
        : null;
  const ok = !nameIssue && !url && !draft.headers.some(headerIssue);
  const save = () => {
    editDoc("fetch", (d) => {
      const rest = Object.fromEntries(Object.entries(d).filter(([k]) => k !== draft.was));
      const old = draft.was ? d[draft.was] : undefined;
      return {
        ...rest,
        [draft.name]: {
          ...old,
          url: draft.url.trim(),
          every: draft.every,
          headers: Object.fromEntries(draft.headers.map((h) => [h.name, h.value])),
        },
      };
    });
    onClose();
  };
  const setHeader = (id: number, x: Partial<RequestDraft["headers"][number]>) =>
    set({ headers: draft.headers.map((h) => (h.id === id ? { ...h, ...x } : h)) });
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title={draft.was ? "Запрос" : "Новый запрос"}
      footer={
        <Button look="solid" size="l" className="flex-1" disabled={!ok} onClick={save}>
          {draft.was ? "Сохранить" : "Добавить"}
        </Button>
      }
    >
      <div className="space-y-5">
        <TextField
          label="Имя"
          value={draft.name}
          onChange={(name) => set({ name })}
          error={draft.name ? nameIssue : null}
          hint={REQUESTS.find((r) => r.name === draft.name)?.note ?? "По нему ответ находит страница на устройстве"}
        />
        <TextField
          label="Адрес"
          type="url"
          inputMode="url"
          value={draft.url}
          onChange={(v) => set({ url: v })}
          error={draft.url.length > 8 ? url : null}
        />
        <NumberField
          label="Повторять каждые, секунд"
          value={draft.every}
          min={15}
          max={1e9}
          onChange={(every) => set({ every })}
        />
        <div>
          <p className="mb-2 text-[14px] text-soft">Заголовки</p>
          <div className="space-y-4">
            {draft.headers.map((h) => (
              <div key={h.id} className="flex appear items-start gap-1 border-b border-line pb-4">
                <div className="min-w-0 flex-1 space-y-3">
                  <TextField
                    label="Название"
                    value={h.name}
                    placeholder="Authorization"
                    onChange={(name) => setHeader(h.id, { name })}
                    error={h.name ? headerIssue(h) : null}
                  />
                  <SecretField
                    label="Значение"
                    value={h.value}
                    onChange={(value) => setHeader(h.id, { value })}
                    placeholder="Bearer …"
                  />
                </div>
                <IconButton
                  label="Убрать заголовок"
                  className="mt-7"
                  onClick={() => set({ headers: draft.headers.filter((x) => x.id !== h.id) })}
                >
                  <X className="size-4" />
                </IconButton>
              </div>
            ))}
          </div>
          <Button
            className="mt-3"
            onClick={() =>
              set({
                headers: [
                  ...draft.headers,
                  {
                    id: Math.max(-1, ...draft.headers.map((h) => h.id)) + 1,
                    name: draft.headers.length ? "" : "Authorization",
                    value: "",
                  },
                ],
              })
            }
          >
            <Plus className="size-4" /> Заголовок
          </Button>
        </div>
      </div>
    </Sheet>
  );
}
