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
  entryPoints: { app: "src/main.tsx", resources: "src/resources.tsx" },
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
for (const page of ["index.html", "resources.html"]) await cp(at(page), at(`dist/${page}`));
await cp(at("src/kit/seti/LICENSE.txt"), at("dist/seti-LICENSE.txt"));
for (const name of await readdir(at(fonts))) {
  if (name.endsWith("-OFL.txt")) await cp(at(`${fonts}/${name}`), at(`dist/fonts/${name}`));
}
