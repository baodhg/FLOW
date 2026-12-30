import { cp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { context } from "esbuild";
import { at, page } from "./bundle.mjs";

const port = Number(process.argv[process.argv.indexOf("--port") + 1]) || 5173;
const out = at("../target/ui-preview");

await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });
await writeFile(`${out}/index.html`, (await readFile(at("index.html"), "utf8")).replace('src="app.js"', 'src="preview.js"').replace('href="app.css"', 'href="preview.css"'));
await cp(at("src/kit/fonts"), `${out}/fonts`, { recursive: true });

const builder = await context({
  ...page,
  entryPoints: { preview: "preview/main.ts" },
  outdir: out,
  sourcemap: true,
  define: { "process.env.NODE_ENV": '"development"' },
  loader: { ...page.loader, ".rs": "text" },
});
await builder.watch();
const { hosts } = await builder.serve({ host: "127.0.0.1", port, servedir: out });
console.log(`preview at http://${hosts[0]}:${port}`);
