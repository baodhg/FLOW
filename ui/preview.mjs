import { cp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { context } from "esbuild";
import { xtermWithFrozenPrototype } from "./frozenPrototype.mjs";

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const port = Number(process.argv[process.argv.indexOf("--port") + 1]) || 5173;
const out = at("../target/ui-preview");

await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });
await writeFile(`${out}/index.html`, (await readFile(at("index.html"), "utf8")).replace('src="app.js"', 'src="preview.js"').replace('href="app.css"', 'href="preview.css"'));
await cp(at("src/kit/fonts"), `${out}/fonts`, { recursive: true });

const builder = await context({
  absWorkingDir: at("."),
  entryPoints: { preview: "preview/main.ts" },
  outdir: out,
  bundle: true,
  format: "esm",
  target: ["safari17", "chrome120"],
  jsx: "automatic",
  sourcemap: true,
  define: { "process.env.NODE_ENV": '"development"' },
  loader: { ".woff2": "file", ".rs": "text" },
  assetNames: "fonts/[name]",
  plugins: [xtermWithFrozenPrototype],
});
await builder.watch();
const { hosts } = await builder.serve({ host: "127.0.0.1", port, servedir: out });
console.log(`preview at http://${hosts[0]}:${port}`);
