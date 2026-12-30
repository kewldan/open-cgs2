export const BASE = process.env.NEXT_PUBLIC_BASE_PATH ?? "";

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
    public path?: string,
    public retryAfter?: number,
  ) {
    super(message);
  }
}

let onUnauthorized: () => void = () => {};
export function setUnauthorizedHandler(f: () => void) {
  onUnauthorized = f;
}

export async function request<T>(
  method: "GET" | "POST" | "PUT",
  path: string,
  body?: unknown,
  init: RequestInit = {},
): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`${BASE}/api${path}`, {
      method,
      credentials: "same-origin",
      ...(method === "GET"
        ? {}
        : { headers: { "Content-Type": "application/json" }, body: JSON.stringify(body ?? {}) }),
      ...init,
    });
  } catch (e) {
    if (e instanceof DOMException && e.name === "AbortError") throw e;
    throw new ApiError(0, "Нет связи с сервером");
  }
  const text = await res.text();
  let data: unknown;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = null;
  }
  if (res.ok) return data as T;
  if (res.status === 401 && path !== "/login") onUnauthorized();
  const o = (data ?? {}) as { error?: string; path?: string };
  const fallback =
    res.status === 504
      ? "Устройство не ответило"
      : res.status === 401
        ? "Нужно войти"
        : res.status === 429
          ? "Слишком много попыток"
          : `Ошибка сервера (${res.status})`;
  throw new ApiError(
    res.status,
    res.status === 504 ? fallback : (o.error ?? fallback),
    o.path,
    Number(res.headers.get("Retry-After")) || undefined,
  );
}

export interface Calls {
  screen: { on: boolean };
  reboot: object;
  poweroff: object;
  restart_screen: object;
  restart_sensors: object;
  update_check: object;
  test_sound: { kind: "alarm" | "alert" | "voice"; ringtone?: string };
  stop_sound: object;
  fireworks: { on: boolean };
  message: { text: string; seconds: number };
  wifi_scan: object;
  wifi_connect: { ssid: string; psk: string; key: string };
  wifi_select: { ssid: string };
  wifi_forget: { ssid: string };
  plug: { on: boolean };
  plug_pair: { code: string };
  plug_unpair: object;
  logs: { name: string; lines: number };
}
export type Op = keyof Calls;

export async function call<O extends Op>(op: O, args: Calls[O]): Promise<unknown> {
  const r = await request<{ value?: unknown } | null>("POST", "/call", { op, args });
  return r?.value;
}

export type HistoryRange = "24h" | "7d" | "30d" | "1y";
export interface History {
  step: number;
  columns: string[];
  rows: (number | null)[][];
}
export interface PanelEvent {
  id: number;
  at: number;
  kind: "online" | "offline" | "panel" | "device" | "call" | "update" | "error";
  name: string | null;
  text: string | null;
}
