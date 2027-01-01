import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { xtermWithFrozenPrototype } from "./frozenPrototype.mjs";
import { requireNode } from "./nodeVersion.mjs";

requireNode();

export const at = (path) => fileURLToPath(new URL(path, import.meta.url));

export const page = {
  absWorkingDir: at("."),
  entryPoints: { app: "src/main.tsx", resources: "src/resources.tsx" },
  bundle: true,
  format: "esm",
  target: ["safari17", "chrome120"],
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
  loader: { ".woff2": "file" },
  assetNames: "fonts/[name]",
  plugins: [xtermWithFrozenPrototype],
};

export async function webPage(out) {
  await rm(out, { recursive: true, force: true });
  await mkdir(out, { recursive: true });
  await writeFile(`${out}/index.html`, (await readFile(at("index.html"), "utf8")).replace("<script ", '<script type="module" src="bridge.js"></script>\n    <script '));
  return { ...page, entryPoints: { ...page.entryPoints, bridge: "web/bridge.ts" }, outdir: out, sourcemap: true, logLevel: "warning" };
}
