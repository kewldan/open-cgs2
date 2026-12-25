// `bun run dev:mock`: the mock server and `next dev` pointed at it.
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const port = process.env.MOCK_PORT ?? "4600";
const env = { ...process.env, MOCK_PORT: port, API_PROXY: `http://127.0.0.1:${port}` };
const here = fileURLToPath(new URL(".", import.meta.url));
const children = [
  spawn(process.execPath, [`${here}server.mjs`], { stdio: "inherit", env }),
  spawn(`${here}../node_modules/.bin/next`, ["dev", ...process.argv.slice(2)], {
    stdio: "inherit",
    env,
    cwd: `${here}..`,
  }),
];
const stop = () => children.forEach((c) => c.kill());
for (const c of children) c.on("exit", stop);
process.on("SIGINT", stop);
process.on("SIGTERM", stop);
