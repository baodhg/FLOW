import assert from "node:assert/strict";
import { afterEach, test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";

type Overrides = Record<string, unknown>;
interface Catalog {
  setLanguage: (language: "en" | "vi") => void;
  inEveryLanguage: <T>(read: () => T) => T[];
  MODULES: { id: string; title: string; keywords: string; settings: string[] }[];
  SETTINGS: Record<string, { label: string; keywords?: string }>;
  matchesWords: (query: string, ...texts: (string | undefined)[]) => boolean;
  valueOf: (overrides: Overrides, id: string) => unknown;
  withValue: (overrides: Overrides, id: string, value: unknown) => Overrides;
}

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  export * from "./settingsCatalog";
  export { inEveryLanguage, setLanguage } from "../language";
`,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  loader: { ".css": "empty" },
  define: { "process.env.NODE_ENV": '"production"' },
});
const catalog = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as Catalog;
const ID = "appearance.language";

afterEach(() => catalog.setLanguage("en"));

test("ngôn ngữ đứng đầu mục Giao diện và mặc định là tiếng Anh", () => {
  assert.equal(catalog.MODULES[0]!.settings[0], ID);
  assert.equal(catalog.valueOf({}, ID), "en");
  assert.equal(catalog.valueOf({ [ID]: "fr" }, ID), "en");
});

test("chỉ lưu khi chọn khác mặc định, về tiếng Anh thì bỏ khỏi tệp cài đặt", () => {
  const chosen = catalog.withValue({}, ID, "vi");
  assert.deepEqual(chosen, { [ID]: "vi" });
  assert.deepEqual(catalog.withValue(chosen, ID, "en"), {});
});

test("mục cài đặt nạp trước vẫn đổi nhãn khi đổi ngôn ngữ", () => {
  assert.deepEqual([catalog.MODULES[0]!.title, catalog.SETTINGS[ID]!.label], ["Appearance", "Language"]);
  catalog.setLanguage("vi");
  assert.deepEqual([catalog.MODULES[0]!.title, catalog.SETTINGS[ID]!.label], ["Giao diện", "Ngôn ngữ"]);
});

test("tìm được mục ngôn ngữ bằng cả hai thứ tiếng, gõ không dấu vẫn khớp", () => {
  const setting = catalog.SETTINGS[ID]!;
  const words = catalog.inEveryLanguage(() => [setting.label, setting.keywords]).flat();
  for (const query of ["language", "ngon ngu", "tiếng việt", "english"]) assert.ok(catalog.matchesWords(query, ...words), query);
});
