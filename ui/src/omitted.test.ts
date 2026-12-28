import assert from "node:assert/strict";
import { test } from "node:test";
import { entriesOf, isSecret } from "./localChanges.ts";
import { omittedTag, omittedTip } from "./omitted.ts";

test("tệp ẩn diff ghi bằng thuật ngữ dev, phân biệt lockfile với minified", () => {
  const tag = (path: string, reason: string) => [omittedTag({ path, reason }), omittedTip({ path, reason })];
  assert.deepEqual(tag(".env", "sensitive_path"), ["secret", "Diff ẩn: có thể chứa secret (.env, key, credential)"]);
  assert.deepEqual(tag("Cargo.lock", "lock_or_minified"), ["lockfile", "Diff ẩn: lockfile, sinh tự động"]);
  assert.deepEqual(tag("dist/app.min.js", "lock_or_minified"), ["minified", "Diff ẩn: minified, sinh tự động"]);
  assert.equal(tag("logo.png", "binary")[0], "ảnh");
  assert.deepEqual(tag("a", "lý do mới"), ["lý do mới", "Diff ẩn: lý do mới"]);
});

test("tệp ẩn diff giữ trạng thái Git và số dòng trong danh sách thay đổi", () => {
  const omitted = [{ path: "Cargo.lock", reason: "lock_or_minified", status: "modified" as const, added: 2, removed: 1 }, { path: ".env", reason: "sensitive_path", status: "untracked" as const, added: null, removed: null }];
  const entries = entriesOf("unstaged", { files: [], omitted } as unknown as Parameters<typeof entriesOf>[1]);
  assert.deepEqual(entries.map((entry) => [entry.path, entry.omitted?.status, entry.omitted?.added, isSecret(entry)]), [[".env", "untracked", null, true], ["Cargo.lock", "modified", 2, false]]);
});
