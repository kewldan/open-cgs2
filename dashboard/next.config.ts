import type { NextConfig } from "next";
import { PHASE_DEVELOPMENT_SERVER } from "next/constants";

// "" or "/PATH": where the server is reached from outside.
const basePath = (process.env.BASE_PATH ?? "").replace(/\/+$/, "");

export default function config(phase: string): NextConfig {
  const common: NextConfig = {
    basePath,
    trailingSlash: true,
    reactStrictMode: true,
    // `next dev` would otherwise write an AGENTS.md here.
    agentRules: false,
    experimental: { agentUpgrade: false },
    env: { NEXT_PUBLIC_BASE_PATH: basePath },
  };
  if (phase !== PHASE_DEVELOPMENT_SERVER) return { ...common, output: "export" };
  // Only `next dev` proxies the API: to the mock, or to a real server given in API_PROXY.
  const api = process.env.API_PROXY ?? "http://127.0.0.1:4600";
  return {
    ...common,
    skipTrailingSlashRedirect: true,
    allowedDevOrigins: ["127.0.0.1"],
    rewrites: async () => [{ source: "/api/:path*", destination: `${api}/api/:path*` }],
  };
}
