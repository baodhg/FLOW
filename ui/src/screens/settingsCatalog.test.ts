import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";

interface Catalog {
  setLanguage: (language: "en" | "vi") => void;
  SETTINGS: Record<string, { min?: number; max?: number; initial: unknown }>;
  askLimits: (overrides: Record<string, unknown>) => { budget: number; excerpts: number } | { problem: string };
}
const folder = fileURLToPath(new URL("..", import.meta.url));
const { outputFiles } = buildSync({
  stdin: { contents: `export { setLanguage } from "./language"; export { SETTINGS, askLimits } from "./screens/settingsCatalog";`, resolveDir: folder },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
});
const { setLanguage, SETTINGS, askLimits } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as Catalog;
setLanguage("vi");

const catalog = readFileSync(`${folder}/screens/settingsCatalog.ts`, "utf8");
const consumers = readdirSync(folder, { recursive: true, encoding: "utf8" })
  .filter((name) => /\.tsx?$/.test(name) && !/\.test\.ts$|screens\/Settings|settingsCatalog\.ts$/.test(name))
  .map((name) => readFileSync(`${folder}/${name}`, "utf8"))
  .concat(catalog.slice(catalog.indexOf("export function askLimits"), catalog.indexOf("export function withValue")))
  .join("\n");

test("mọi mục trong Cài đặt đều có nơi dùng ngoài trang Cài đặt", () => {
  assert.deepEqual(Object.keys(SETTINGS).filter((id) => !consumers.includes(`"${id}"`)), []);
  assert.match(consumers, /askLimits\(overrides\)/);
});

test("giới hạn hỏi mã gửi đúng giá trị đã lưu", () => {
  assert.deepEqual(askLimits({}), { budget: 32_000, excerpts: 8 });
  assert.deepEqual(askLimits({ "context.budget_tokens": 12_000, "context.chunk_limit": 3 }), { budget: 12_000, excerpts: 3 });
});

test("giá trị lưu quá lớn hoặc không phải số bị từ chối kèm lý do, không tự thay bằng mặc định", () => {
  for (const [id, value] of [["context.budget_tokens", 99_999], ["context.budget_tokens", "many"], ["context.chunk_limit", 0], ["context.chunk_limit", null]] as const) {
    const answer = askLimits({ [id]: value });
    assert.ok("problem" in answer, id);
    assert.ok(answer.problem.includes(JSON.stringify(value)), answer.problem);
  }
});

test("khoảng cho phép trên giao diện khớp với lõi", () => {
  const core = readFileSync(`${folder}/../../desk/src/ask.rs`, "utf8");
  for (const [id, name] of [["context.budget_tokens", "TOKEN_BUDGET"], ["context.chunk_limit", "EXCERPTS_PER_SEARCH"]] as const) {
    const [, min, max] = new RegExp(`const ${name}: RangeInclusive<usize> = ([\\d_]+)\\.\\.=([\\d_]+);`).exec(core)!;
    assert.deepEqual([SETTINGS[id]!.min, SETTINGS[id]!.max], [min, max].map((text) => Number(text!.replaceAll("_", ""))));
  }
});
