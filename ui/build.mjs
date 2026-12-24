import { cp, mkdir, readdir, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { xtermWithFrozenPrototype } from "./frozenPrototype.mjs";

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const fonts = "src/kit/fonts";

await rm(at("dist"), { recursive: true, force: true });
await mkdir(at("dist/fonts"), { recursive: true });
await build({
  absWorkingDir: at("."),
  entryPoints: { app: "src/main.tsx" },
  outdir: "dist",
  bundle: true,
  format: "esm",
  target: ["safari17", "chrome120"],
  jsx: "automatic",
  minify: true,
  define: { "process.env.NODE_ENV": '"production"' },
  loader: { ".woff2": "file" },
  assetNames: "fonts/[name]",
  legalComments: "linked",
  plugins: [xtermWithFrozenPrototype],
});
await cp(at("index.html"), at("dist/index.html"));
for (const name of await readdir(at(fonts))) {
  if (name.endsWith("-OFL.txt")) await cp(at(`${fonts}/${name}`), at(`dist/fonts/${name}`));
}
