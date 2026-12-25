"use client";

import { ArrowRight, LoaderCircle } from "lucide-react";
import { motion, useAnimationControls } from "motion/react";
import { useRouter } from "next/navigation";
import { useEffect, useState } from "react";

import { ApiError, request } from "@/lib/api";
import { useNow } from "@/lib/hooks";

import { Flap } from "../twin/twin";
import { cx } from "../ui/cx";

const two = (n: number) => String(n).padStart(2, "0");

/** The device asleep: its clock, and the password in place of the readings. */
export function LoginPage() {
  const router = useRouter();
  const now = useNow();
  const shake = useAnimationControls();
  const [password, setPassword] = useState("");
  const [state, setState] = useState<"idle" | "busy" | "open">("idle");
  const [error, setError] = useState<string | null>(null);
  const [until, setUntil] = useState(0);
  const wait = Math.max(0, Math.ceil((until - now) / 1000));
  // Zero in the prebuilt page, whose time zone is the build machine's: no date from it.
  const date = new Date(now);

  useEffect(() => {
    // Someone with a good session has nothing to do here.
    fetch(`${process.env.NEXT_PUBLIC_BASE_PATH ?? ""}/api/me`, { credentials: "same-origin" }).then(
      (r) => r.status === 204 && router.replace("/"),
      () => {},
    );
  }, [router]);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password || state !== "idle" || wait) return;
    setState("busy");
    setError(null);
    try {
      await request("POST", "/login", { password });
      setState("open");
      setTimeout(() => router.replace("/"), 520);
    } catch (err) {
      const { status, message, retryAfter } = err as ApiError;
      setState("idle");
      if (status === 429) setUntil(Date.now() + (retryAfter ?? 30) * 1000);
      setError(status === 401 ? "Пароль не подошёл" : status === 429 ? "Слишком много попыток" : message);
      setPassword("");
      void shake.start({ x: [0, -12, 11, -8, 5, 0], transition: { duration: 0.42 } });
    }
  };
  return (
    <main className="grid min-h-dvh place-items-center overflow-hidden p-5">
      <div className="ambient" aria-hidden>
        <i />
        <i />
      </div>
      <motion.div
        animate={state === "open" ? { scale: 1.12, opacity: 0 } : { scale: 1, opacity: 1 }}
        transition={{ duration: 0.5, ease: [0.5, 0, 0.8, 0.4] }}
        className="w-full max-w-[min(420px,calc(100dvh-40px))]"
      >
        <motion.div
          animate={shake}
          className="relative aspect-square rounded-[11%] bg-black p-[3.2%] text-white shadow-[inset_0_0_0_1px_rgb(255_255_255/0.16),inset_0_2px_3px_rgb(255_255_255/0.22),0_30px_90px_rgb(0_0_0/0.5)]"
        >
          <h1 className="sr-only">Вход в панель CGS2</h1>
          <div className="@container relative size-full overflow-hidden rounded-[8.5%] bg-[#1a1a1b]">
            <div
              aria-hidden
              className={cx("absolute inset-0 transition-opacity duration-700", now ? "opacity-100" : "opacity-0")}
            >
              <p
                className="absolute inset-x-0 text-center text-[#b5b5b8] first-letter:uppercase"
                style={{ top: "11.5%", fontSize: "5cqw" }}
              >
                {now ? date.toLocaleDateString("ru-RU", { weekday: "long", day: "numeric", month: "long" }) : null}
              </p>
              <Flap x={30} value={now ? two(date.getHours()) : "00"} live />
              <Flap x={370} value={now ? two(date.getMinutes()) : "00"} live />
            </div>
            <form onSubmit={(e) => void submit(e)} className="absolute inset-x-[4.2%] bottom-[4.6%]">
              <label htmlFor="password" className="sr-only">
                Пароль
              </label>
              <div className="flex h-14 items-center rounded-full bg-black shadow-[inset_0_0_0_1px_rgb(255_255_255/0.2)] transition-shadow focus-within:shadow-[inset_0_0_0_2px_#5fdcff] short:h-12">
                <input
                  id="password"
                  type="password"
                  autoComplete="current-password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={wait ? `Подождите ${wait} с` : (error ?? "Пароль")}
                  aria-describedby="login-note"
                  aria-invalid={!!error}
                  className={cx(
                    "h-full min-w-0 flex-1 rounded-full bg-transparent pl-6 text-white outline-none",
                    error ? "placeholder:text-[#ff8a83]" : "placeholder:text-[#96969a]",
                  )}
                />
                <button
                  type="submit"
                  aria-label="Войти"
                  disabled={!password || state !== "idle" || wait > 0}
                  className="mr-1.5 grid size-11 shrink-0 press place-items-center rounded-full bg-white text-black disabled:opacity-30"
                >
                  {state === "busy" ? <LoaderCircle className="size-5 spin" /> : <ArrowRight className="size-5" />}
                </button>
              </div>
              <p id="login-note" role="alert" className="sr-only">
                {wait ? `Слишком много попыток, подождите` : error}
              </p>
            </form>
          </div>
        </motion.div>
      </motion.div>
    </main>
  );
}
