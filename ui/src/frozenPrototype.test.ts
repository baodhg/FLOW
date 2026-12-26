import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { test } from "node:test";
import { defineInheritedNames } from "../frozenPrototype.mjs";

const xterm = new URL("../node_modules/@xterm/xterm/lib/xterm.mjs", import.meta.url);
const LOAD = `
  Object.freeze(Object.prototype);
  globalThis.window = globalThis;
  import(process.argv[1]).then((loaded) => console.log(typeof loaded.Terminal));
`;

test("xterm nạp được khi Desk khoá Object.prototype", async () => {
  const folder = await mkdtemp(join(tmpdir(), "flow-ui-"));
  try {
    const file = join(folder, "xterm.mjs");
    await writeFile(file, defineInheritedNames(await readFile(xterm, "utf8")));
    const output = execFileSync(process.execPath, ["--input-type=module", "-e", LOAD, pathToFileURL(file).href], { encoding: "utf8" });
    assert.equal(output.trim(), "function");
  } finally {
    await rm(folder, { recursive: true });
  }
});

test("bản xterm đổi cách viết thì build dừng thay vì ra trang trắng", () => {
  assert.throws(() => defineInheritedNames("const a = 1;"), /xterm/);
});
