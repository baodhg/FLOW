import { readFile } from "node:fs/promises";

const ASSIGNMENT = /\b(\w+)\.toString=(\w+)(?=[;,])/g;

export function defineInheritedNames(source) {
  const found = source.match(ASSIGNMENT)?.length ?? 0;
  if (found !== 1) throw new Error(`expected one toString assignment in xterm, found ${found}`);
  return source.replace(ASSIGNMENT, 'Object.defineProperty($1,"toString",{value:$2})');
}

export const xtermWithFrozenPrototype = {
  name: "xterm-with-frozen-prototype",
  setup(build) {
    build.onLoad({ filter: /@xterm\/xterm\/lib\/xterm\.mjs$/ }, async ({ path }) => ({
      contents: defineInheritedNames(await readFile(path, "utf8")),
      loader: "js",
    }));
  },
};
