import { isObject } from "./merge";

/** A secret as the browser sees it: "" unset, a pointer when the server has one, a string typed just now. */
export type Secret = string | { $secret: string };

export type SecretState = "unset" | "stored" | "typed";

export function secretState(s: Secret): SecretState {
  if (typeof s !== "string") return "stored";
  return s === "" ? "unset" : "typed";
}

export function asSecret(v: unknown): Secret {
  if (typeof v === "string") return v;
  if (isObject(v) && typeof v.$secret === "string") return { $secret: v.$secret };
  return "";
}

const escape = (key: string) => key.replaceAll("~", "~0").replaceAll("/", "~1");
export const pointer = (path: string[]) => path.map((k) => `/${escape(k)}`).join("");

/** Where a document keeps its secrets. */
export function secretPaths(name: string, value: unknown): string[][] {
  if (!isObject(value)) return [];
  switch (name) {
    case "github":
      return [["token"]];
    case "spotify":
      return [["client_secret"], ["refresh_token"]];
    case "config":
      return isObject(value.mqtt) ? [["mqtt", "password"]] : [];
    case "fetch":
      return Object.entries(value).flatMap(([req, v]) =>
        isObject(v) && isObject(v.headers) ? Object.keys(v.headers).map((h) => [req, "headers", h]) : [],
      );
    default:
      return [];
  }
}

function get(value: unknown, path: string[]): unknown {
  return path.reduce<unknown>((v, key) => (isObject(v) ? v[key] : undefined), value);
}

function set(value: unknown, path: string[], to: unknown): unknown {
  const [key, ...rest] = path;
  if (key === undefined) return to;
  return isObject(value) ? { ...value, [key]: set(value[key], rest, to) } : value;
}

/** What the server will show of a document it has just been sent: no plain secret, pointers to where they are now. */
export function redact(name: string, value: unknown): unknown {
  return secretPaths(name, value).reduce((v, path) => {
    const s = get(v, path);
    return s === "" || s === undefined ? v : set(v, path, { $secret: pointer(path) });
  }, value);
}

/** After `sent` was stored, secrets still named by their old place in `value` are named by the new one. */
export function repoint(name: string, sent: unknown, value: unknown): unknown {
  const moved = new Map<string, string>();
  for (const path of secretPaths(name, sent)) {
    const s = get(sent, path);
    if (isObject(s) && typeof s.$secret === "string") moved.set(s.$secret, pointer(path));
  }
  return secretPaths(name, value).reduce((v, path) => {
    const s = get(v, path);
    const to = isObject(s) && typeof s.$secret === "string" ? moved.get(s.$secret) : undefined;
    return to ? set(v, path, { $secret: to }) : v;
  }, value);
}
