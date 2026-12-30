import { cp, mkdir, readdir, rm } from "node:fs/promises";
import { build } from "esbuild";
import { at, page } from "./bundle.mjs";

const fonts = "src/kit/fonts";

await rm(at("dist"), { recursive: true, force: true });
await mkdir(at("dist/fonts"), { recursive: true });
await build({ ...page, outdir: "dist", minify: true, legalComments: "linked" });
for (const name of ["index.html", "resources.html"]) await cp(at(name), at(`dist/${name}`));
await cp(at("src/kit/seti/LICENSE.txt"), at("dist/seti-LICENSE.txt"));
for (const name of await readdir(at(fonts))) {
  if (name.endsWith("-OFL.txt")) await cp(at(`${fonts}/${name}`), at(`dist/fonts/${name}`));
}
