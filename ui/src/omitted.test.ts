import assert from "node:assert/strict";
import { test } from "node:test";
import type { DiffFile, DiffReport } from "./core.ts";
import { entriesOf, isSecret } from "./localChanges.ts";
import { isLoadable, omittedTag, omittedTip, withLoaded } from "./omitted.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

test("tệp ẩn diff ghi bằng thuật ngữ dev, phân biệt lockfile với minified", () => {
  const tag = (path: string, reason: string) => [omittedTag({ path, reason }), omittedTip({ path, reason })];
  assert.deepEqual(tag(".env", "sensitive_path"), ["secret", "Diff ẩn: có thể chứa secret (.env, key, credential)"]);
  assert.deepEqual(tag("Cargo.lock", "lock_or_minified"), ["lockfile", "Load diff: lockfile, sinh tự động"]);
  assert.deepEqual(tag("dist/app.min.js", "lock_or_minified"), ["minified", "Load diff: minified, sinh tự động"]);
  assert.equal(tag("logo.png", "binary")[0], "ảnh");
  assert.deepEqual(tag("a", "lý do mới"), ["lý do mới", "Diff ẩn: lý do mới"]);
});

test("tệp ẩn diff giữ trạng thái Git và số dòng trong danh sách thay đổi", () => {
  const omitted = [{ path: "Cargo.lock", reason: "lock_or_minified", status: "modified" as const, added: 2, removed: 1 }, { path: ".env", reason: "sensitive_path", status: "untracked" as const, added: null, removed: null }];
  const entries = entriesOf("unstaged", { files: [], omitted } as unknown as Parameters<typeof entriesOf>[1]);
  assert.deepEqual(entries.map((entry) => [entry.path, entry.omitted?.status, entry.omitted?.added, isSecret(entry)]), [[".env", "untracked", null, true], ["Cargo.lock", "modified", 2, false]]);
});

const report = (files: string[], omitted: [string, string][], truncated = false): DiffReport => ({
  worktree: "", base_branch: "", merge_base: "", redacted_lines: 1, truncated,
  files: files.map((path): DiffFile => ({ path, status: "modified", old_path: null, hunks: [] })),
  omitted: omitted.map(([path, reason]) => ({ path, reason, status: "modified", added: 2, removed: 1 })),
});

test("lockfile, dotfile, tệp build và tệp lớn mở được diff; secret thì không", () => {
  const can = (path: string, reason: string) => isLoadable({ path, reason });
  assert.ok(["hidden", "build_directory", "lock_or_minified", "size_limit", "too_large"].every((reason) => can("a", reason)));
  assert.ok(!["sensitive_path", "binary", "not_text", "not_a_file", "unreadable", "whitespace_only"].some((reason) => can("a", reason)));
  assert.equal(can("to.png", "too_large"), false);
});

test("ghép diff vừa mở vào báo cáo mà không làm mất tệp nào", () => {
  const before = report(["a.ts"], [["Cargo.lock", "lock_or_minified"], [".github/logo.png", "hidden"], [".env", "sensitive_path"], ["go.sum", "lock_or_minified"]]);
  const after = withLoaded(before, new Map([
    ["Cargo.lock", report(["Cargo.lock"], [], true)],
    [".github/logo.png", report([], [[".github/logo.png", "binary"]])],
    ["go.sum", report([], [])],
    ["đã hết.lock", report(["đã hết.lock"], [])],
  ]));
  assert.deepEqual(after.files.map(({ path }) => path), ["a.ts", "Cargo.lock"]);
  assert.deepEqual(after.omitted.map(({ path, reason, added }) => [path, reason, added]), [[".github/logo.png", "binary", 2], [".env", "sensitive_path", 2], ["go.sum", "lock_or_minified", 2]]);
  assert.deepEqual([after.redacted_lines, after.truncated], [4, true]);
});
