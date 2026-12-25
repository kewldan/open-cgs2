import Link from "next/link";

export default function NotFound() {
  return (
    <main className="grid min-h-dvh place-content-center gap-3 p-8 text-center">
      <p className="num text-[9rem] leading-none font-light">404</p>
      <p className="text-soft">Такой страницы нет.</p>
      <Link
        href="/"
        className="mt-4 inline-flex h-12 press items-center justify-center rounded-full bg-fg px-6 font-medium text-bg"
      >
        На обзор
      </Link>
    </main>
  );
}
