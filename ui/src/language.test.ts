import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { afterEach, test } from "node:test";
import { fileURLToPath } from "node:url";
import { count, exactTime, fileSize, joined, shortAge } from "./format.ts";
import { inEveryLanguage, isLanguage, labels, setLanguage, t } from "./language.ts";
import { en } from "./locales/en.ts";
import { vi } from "./locales/vi.ts";
import { CHECK_LABELS } from "./pullRequest.ts";

const VIETNAMESE = /[àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ]/iu;
const SLOT = /\{(\w+)/g;
const slotsOf = (text: string) => [...new Set([...text.matchAll(SLOT)].map(([, name]) => name))].sort();

afterEach(() => setLanguage("en"));

test("mặc định là tiếng Anh, chọn tiếng Việt thì cùng câu đổi theo", () => {
  assert.equal(t("openFolder"), "Open folder");
  setLanguage("vi");
  assert.equal(t("openFolder"), "Mở thư mục");
});

test("số, dung lượng, tuổi và ngày viết theo ngôn ngữ đang chọn", () => {
  const at = new Date(2026, 11, 29, 9, 5).getTime();
  assert.deepEqual([count(8000), joined(fileSize(1_500_000)), shortAge(at, at)], ["8,000", "1.5 MB", "now"]);
  assert.match(exactTime(at), /12\/29\/2026/);
  setLanguage("vi");
  assert.deepEqual([count(8000), joined(fileSize(1_500_000)), shortAge(at, at)], ["8.000", "1,5 MB", "vừa"]);
  assert.match(exactTime(at), /29\/12\/2026/);
});

test("tiếng Anh chia số ít và số nhiều theo số đang hiện", () => {
  assert.equal(t("countFiles", { count: count(1) }), "1 file");
  assert.equal(t("countFiles", { count: count(0) }), "0 files");
  assert.equal(t("countFiles", { count: count(1200) }), "1,200 files");
});

test("giá trị chèn vào giữ nguyên ký tự đặc biệt", () => {
  assert.equal(t("openCommitSubject", { subject: "fix $& {count}" }), "Open commit fix $& {count}");
});

test("nhãn khai báo sẵn trong module đổi theo ngôn ngữ chọn sau khi nạp", () => {
  const titles = labels({ open: "openFolder" });
  assert.deepEqual({ ...titles }, { open: "Open folder" });
  const before = CHECK_LABELS.passed;
  setLanguage("vi");
  assert.deepEqual([before, CHECK_LABELS.passed], ["Passed", "Đạt"]);
  assert.deepEqual({ ...titles }, { open: "Mở thư mục" });
});

test("đọc ở mọi ngôn ngữ rồi trả lại ngôn ngữ đang chọn, kể cả khi lỗi", () => {
  assert.deepEqual(inEveryLanguage(() => t("openFolder")), ["Open folder", "Mở thư mục"]);
  assert.throws(() => inEveryLanguage(() => { throw new Error("stop"); }));
  assert.equal(t("openFolder"), "Open folder");
});

test("chỉ nhận ngôn ngữ có bộ chữ", () => {
  assert.deepEqual(["en", "vi", "fr", null, "toString"].map(isLanguage), [true, true, false, false, false]);
});

test("hai bộ chữ cùng câu, cùng tham số và không lẫn ngôn ngữ", () => {
  assert.deepEqual(Object.keys(vi), Object.keys(en));
  for (const key of Object.keys(en) as (keyof typeof en)[]) {
    assert.deepEqual(slotsOf(vi[key]), slotsOf(en[key]), key);
    assert.doesNotMatch(en[key], VIETNAMESE, key);
    assert.ok(en[key].trim() && vi[key].trim(), key);
  }
});

test("chữ tiếng Việt chỉ nằm trong bộ chữ, câu không bị đọc một lần lúc nạp module", () => {
  const root = fileURLToPath(new URL(".", import.meta.url));
  const allowed: Record<string, RegExp> = { "language.ts": /Tiếng Việt/, "agentText.ts": /tại máy/, "kit/fold.ts": /[đĐ]/g };
  const files = readdirSync(root, { recursive: true, encoding: "utf8" }).filter((name) => /\.tsx?$/.test(name) && !name.endsWith(".test.ts") && !name.startsWith("locales"));
  assert.ok(files.length > 100);
  for (const name of files) {
    const text = readFileSync(`${root}${name}`, "utf8").replace(allowed[name] ?? /$^/, "");
    let isTable = false;
    text.split("\n").forEach((line, index) => {
      assert.doesNotMatch(line, VIETNAMESE, `${name}:${index + 1}`);
      if (/^\S/.test(line)) isTable = /^(export )?const \w+(: .+?)? = [[{]+$/.test(line);
      const isRead = /=>|\bget |\breturn /.test(line.split(/\bt\(/)[0]!);
      if (isTable || /^(export )?const /.test(line)) assert.ok(isRead || !/(?<![\w.])t\("/.test(line), `${name}:${index + 1}`);
    });
  }
});
