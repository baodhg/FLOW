import assert from "node:assert/strict";
import { test } from "node:test";
import { contextText } from "./agentWorkflow.ts";
import type { ContextAttachment } from "./agentWorkflow.ts";
import { withOrigins } from "./contextOrigin.ts";
import type { LocalChanges } from "./core.ts";

const report = (files: string[], omitted: string[] = []) => ({ worktree: "/repo/a", base_branch: "", merge_base: "", files: files.map((path) => ({ path, status: "modified" as const, old_path: null, hunks: [] })), omitted: omitted.map((path) => ({ path, reason: "lockfile", status: null, added: null, removed: null })), redacted_lines: 0, truncated: false });
const changes = (extra: Partial<LocalChanges> = {}): LocalChanges => ({ branch: "work", head: "0123456789abcdef0123456789abcdef01234567", upstream: null, ahead: 0, behind: 0, is_pushed: false, pending: null, rebasing: null, conflicts: [], staged_revision: null, staged: report([]), unstaged: report([]), stamps: {}, secrets: [], is_settled: true, ...extra });
const picked = (label = "src/a.ts", extra: Partial<ContextAttachment> = {}): ContextAttachment => ({ worktree: "/repo/a", label, first: 1, lines: ["x"], file: label, ...extra });
const lineOf = async (attachment: ContextAttachment, now: Partial<LocalChanges> = {}) => contextText((await withOrigins([attachment], async () => changes(now)))[0]!).split("\n")[1];

test("đoạn lấy từ tệp nêu nhánh, commit và tệp có thay đổi chưa commit hay không", async () => {
  assert.equal(await lineOf(picked()), "Git: branch work, commit 0123456789ab; Git reports no uncommitted changes in this file.");
  assert.equal(await lineOf(picked(), { unstaged: report(["src/a.ts"]) }), "Git: branch work, commit 0123456789ab; this file has uncommitted changes.");
  assert.equal(await lineOf(picked(), { staged: report(["src/a.ts"]) }), "Git: branch work, commit 0123456789ab; this file has uncommitted changes.");
});

test("tệp bị bỏ khỏi diff vẫn được tính là chưa commit", async () => {
  assert.match((await lineOf(picked("package-lock.json"), { unstaged: report([], ["package-lock.json"]) }))!, /has uncommitted changes/);
});

test("danh sách thay đổi bị cắt thì không khẳng định tệp sạch", async () => {
  assert.match((await lineOf(picked(), { unstaged: { ...report(["b.ts"]), truncated: true } }))!, /uncommitted changes unknown/);
});

test("cây còn đang đổi thì không khẳng định tệp sạch, tệp đã thấy đổi vẫn được nêu", async () => {
  assert.match((await lineOf(picked(), { is_settled: false }))!, /uncommitted changes unknown, files were still changing\.$/);
  assert.match((await lineOf(picked(), { is_settled: false, unstaged: report(["src/a.ts"]) }))!, /this file has uncommitted changes\.$/);
});

test("đang tách khỏi nhánh hoặc chưa có commit thì nói rõ", async () => {
  assert.match((await lineOf(picked(), { branch: null }))!, /^Git: detached, commit 0123456789ab;/);
  assert.match((await lineOf(picked(), { head: null }))!, /^Git: branch work, no commit yet;/);
});

test("thư mục không có Git và lần đọc Git hỏng đều được nêu, không làm mất đoạn trích", async () => {
  assert.equal(contextText((await withOrigins([picked()], undefined))[0]!).split("\n")[1], "Git: this folder is not a Git worktree.");
  const failed = await withOrigins([picked()], async () => { throw new Error("git timed out"); });
  assert.equal(contextText(failed[0]!).split("\n")[1], "Git: state could not be read: git timed out");
});

test("đoạn terminal và log không gắn trạng thái Git, và không đọc Git khi không cần", async () => {
  const { file: _, ...terminal } = picked("Terminal selection");
  const [same] = await withOrigins([terminal], async () => assert.fail("read"));
  assert.deepEqual(same, terminal);
  assert.doesNotMatch(contextText(terminal), /Git:/);
});

test("tên nhánh có ký tự điều khiển hiện thành mã", async () => {
  assert.match((await lineOf(picked(), { branch: "a\u001b[201~b" }))!, /branch a\\u001b\[201~b,/);
});
