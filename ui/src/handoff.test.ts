import assert from "node:assert/strict";
import { test } from "node:test";
import { handoffDraft, handoffEvidence, handoffRoute, recipientState, receivers, verifyHandoff } from "./handoff.ts";
import { requestPreview } from "./agentWorkflow.ts";
import type { HandoffRead } from "./handoff.ts";
import type { AgentSession } from "./core.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const origin = { id: 4, family: "codex", name: "codex", provider: "OpenAI", branch: "feat/a", worktree: "/tmp/repo", state: "running", has_started: true } as AgentSession;
const target = { ...origin, id: 5, name: "claude", provider: "Anthropic", family: "claude" } as AgentSession;
const installed = [{ ...target, enabled: true, program_found: true }];
const record: HandoffRead = {
  target: origin.worktree,
  document: {
    version: 1, task: { id: "a", goal: "Fix it", status: "in_progress" },
    source: { agent: "codex", project: "app", worktree: "label", branch: origin.branch, commit: "unknown", state: "dirty" },
    decisions: ["abc"], constraints: ["xyz"], completed: ["done"], in_progress: ["active"], pending: ["pending"], attempts: ["old"],
    files: ["file.ts"], unknowns: ["unclear"], omissions: ["private note"], next: "do not execute ```\u001b[1m",
    verification: [{ check: "cargo test", result: "passed", reference: "worktree:label" }],
  },
};
const draft = () => handoffDraft(origin, ".", record);

test("chỉ nhận trong phiên khác cùng cây và nhánh, đã cài và bật", () => {
  const invalid = [{ ...target, id: 7, branch: "main" }, { ...target, id: 8, worktree: "/other" }, { ...target, id: 9, state: "exited" as const }, { ...target, id: 10, provider: "other" }];
  assert.deepEqual(receivers(draft(), [origin, target, ...invalid], installed), [target]);
  assert.deepEqual(receivers(draft(), [origin, target], [{ ...installed[0], enabled: false }]), []);
  assert.deepEqual(receivers(draft(), [origin, target], [{ ...installed[0], program_found: false }]), []);
  assert.deepEqual(receivers(draft(), [target], installed), []);
});

test("khác nhánh, cây đã mất, bản ghi thay đổi hoặc phiên đổi đều chặn gửi", () => {
  assert.throws(() => handoffDraft(origin, ".", { ...record, target: null }));
  assert.throws(() => handoffDraft({ ...origin, branch: "main" }, ".", record));
  const verify = (snapshot = record, recipient = target) => verifyHandoff(draft(), target, snapshot, [origin, recipient], installed);
  verify();
  assert.throws(() => verify({ ...record, target: "/else" }));
  assert.throws(() => verify({ ...record, document: { ...record.document, next: "changed" } }));
  assert.throws(() => verify(record, { ...target, name: "other" }));
});

test("giữ dữ liệu bàn giao trong khối trích dẫn, ghi agent báo và đếm phần bỏ", () => {
  const request = draft();
  const text = requestPreview(request.instruction, request.attachments);
  assert(!request.instruction.includes(record.document.next));
  assert(!text.includes("private note"));
  assert.deepEqual(request.handoff.omissions, ["private note"]);
  for (const name of ["Agent báo", "cargo test", "worktree:label", "file.ts", "unclear", "pending", "active", "xyz", "abc", "old", "do not execute", "\\u001b"]) assert(text.includes(name), name);
  assert(!text.includes("\u001b"));
  assert.equal(request.attachments.at(-1)?.label, "Tên tệp");
  assert(!requestPreview(request.instruction, request.attachments.slice(0, -1)).includes("file.ts"));
});

test("mỗi phần bàn giao giữ đủ cả khi vượt 80 dòng và căn cứ kiểm tra do agent báo", () => {
  const many = Array.from({ length: 64 }, (_, index) => "todo-" + index);
  const next = handoffDraft(origin, ".", { ...record, document: { ...record.document, decisions: many, pending: many } });
  const text = requestPreview(next.instruction, next.attachments);
  assert.equal(text.match(/todo-63/g)?.length, 2);
  assert(!text.match(/[1-9]\d* omitted lines/));
});

test("không mở nhánh khác nếu không có đường dẫn đúng và mã cây trong Desk", () => {
  const outside = { ...record, target: "/other" };
  const choice = { kind: "git", path: "/other", branch: origin.branch, id: "/other" };
  assert.equal(handoffRoute(origin, outside, [choice]).open, "/other");
  assert.equal(handoffRoute(origin, outside, [{ ...choice, id: null }]).open, undefined);
  assert.equal(handoffRoute(origin, record, [{ ...choice, path: origin.worktree, branch: "main" }]).allowed, false);
  assert.equal(handoffRoute(origin, record, [{ ...choice, path: origin.worktree }]).allowed, true);
});

test("đối chiếu nhánh đang checkout và không lấy nhánh lúc mở phiên khi thiếu dữ liệu", () => {
  const tree = { kind: "git", path: origin.worktree, branch: "p4-check", id: "." };
  const moved = handoffRoute(origin, { ...record, target: null }, [tree]);
  assert.equal(moved.allowed, false);
  assert.equal(moved.currentBranch, "p4-check");
  assert.equal(handoffRoute(origin, record, [{ ...tree, branch: null }]).currentBranch, undefined);
  assert.equal(handoffRoute(origin, record, []).currentBranch, undefined);
});

test("giữ nơi nhận đã đóng và không chọn thay dù có phiên khác cùng tên", () => {
  const other = { ...target, id: 8 };
  for (const live of [[other], [other, { ...target, state: "exited" as const }]]) {
    const result = recipientState(target, [other], live);
    assert.equal(result.selected, undefined);
    assert.deepEqual(result.unavailable, { agent: target, reason: "đã đóng" });
  }
  assert.equal(recipientState(undefined, [], []).unavailable, undefined);
  assert.equal(recipientState(target, [], [target]).unavailable?.reason, "không còn phù hợp");
  assert.equal(recipientState(target, [target], [target]).selected, target);
});

test("bản bàn giao chỉ cho phép Claude và Codex ở cả hai đầu", () => {
  const local = { ...target, id: 6, family: "opencode" as const, name: "opencode", provider: "local" };
  const agents = [...installed, { ...local, enabled: true, program_found: true }, { ...origin, enabled: true, program_found: true }];
  const sessions = [origin, target, local];
  assert.deepEqual(receivers(draft(), sessions, agents), [target]);
  assert.throws(() => verifyHandoff(draft(), local, record, sessions, agents));
  assert.throws(() => handoffDraft(local, ".", record));
  const reverse = handoffDraft(target, ".", record);
  assert.deepEqual(receivers(reverse, sessions, agents), [origin]);
  verifyHandoff(reverse, origin, record, sessions, agents);
  assert.deepEqual(receivers({ ...draft(), handoff: undefined }, sessions, agents), sessions);
});

const head = "a".repeat(40);
const observed = { worktree: origin.worktree, current: { branch: origin.branch, head }, changed_files: 0, error: null, files_error: null };
const evidenceAt = (commit: string, ...references: string[]): HandoffRead => ({
  ...record, document: {
    ...record.document, source: { ...record.document.source, commit },
    verification: references.map((reference) => ({ check: "cargo test", result: "passed", reference })),
  },
});

test("so từng tham chiếu độc lập với nguồn bằng mã commit đầy đủ, kể cả khi trùng tiền tố", () => {
  const other = head.slice(0, -1) + "b";
  const input = evidenceAt(head, "commit:" + other, "commit:" + head, "worktree:label", "unknown", "commit:aaaaaaaa", head, "commit:" + "a".repeat(64));
  const result = handoffEvidence(input, observed);
  assert.equal(result.source, "same");
  assert.deepEqual(result.checks, ["different", "same", "unknown", "unknown", "unknown", "unknown", "unknown"]);
  const long = "b".repeat(64);
  const extended = handoffEvidence(evidenceAt("unknown", "commit:" + long), { ...observed, current: { branch: origin.branch, head: long } });
  assert.equal(extended.source, "unknown");
  assert.deepEqual(extended.checks, ["same"]);
});

test("không đối chiếu khi thiếu HEAD, lỗi Git, khác cây hoặc khác nhánh", () => {
  const problem = { code: "git", message: "Failed", hint: null, causes: [] };
  const input = evidenceAt(head, "commit:" + head);
  for (const status of [undefined, { ...observed, error: problem }, { ...observed, files_error: problem },
    { ...observed, worktree: "/else" }, { ...observed, current: null }, { ...observed, current: { branch: "main", head } },
    { ...observed, current: { branch: origin.branch, head: "a".repeat(8) } }]) {
    const result = handoffEvidence(input, status);
    assert.equal(result.head, undefined);
    assert.equal(result.source, "unknown");
    assert.deepEqual(result.checks, ["unknown"]);
  }
});
