import assert from "node:assert/strict";
import { test } from "node:test";
import { groupByState, isActive, needsAttention, problemOf, treeActivity, unassigned } from "./activity.ts";
import type { AgentSession, BranchStatus, ChangedFile } from "./core.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const session = (id: number, state: AgentSession["state"], worktree = "/a"): AgentSession => ({ id, name: `agent-${id}`, provider: "Example", family: null, branch: "main", worktree, owns_worktree: false, state, exit_code: null, running_seconds: 0, error: null, has_started: true, setup: null, archive: null, agent_session_id: null, resumed_from: null, resumed_title: null });
const file = (path: string, ...sessions: number[]): ChangedFile => ({ path, status: "modified", changed_at: 1, sessions });
const status = (files: ChangedFile[], files_omitted = 0, worktree = "/a"): BranchStatus => ({ worktree, start: null, current: null, changed_files: files.length, files, files_omitted, files_error: null, trail: null, error: null });
const paths = (files: ChangedFile[]) => files.map(({ path }) => path);

test("nhóm phiên theo trạng thái, việc cần người dùng đứng trước, bỏ nhóm rỗng", () => {
  const groups = groupByState([session(1, "exited"), session(2, "running"), session(3, "failed"), session(4, "waiting"), session(5, "running"), session(6, "setup")]);
  assert.deepEqual(groups.map(({ title, sessions }) => [title, sessions.map(({ id }) => id)]), [
    ["Đang chờ", [4]],
    ["Lỗi", [3]],
    ["Đang setup", [6]],
    ["Đang chạy", [2, 5]],
    ["Đã xong", [1]],
  ]);
});

test("agent bị ngắt rồi agent xong lượt mà còn chạy đứng ngay sau nhóm đang chạy", () => {
  const groups = groupByState([session(1, "exited"), session(2, "done"), session(3, "running"), session(4, "interrupted")]);
  assert.deepEqual(groups.map(({ title, sessions }) => [title, sessions.map(({ id }) => id)]), [
    ["Đang chạy", [3]],
    ["Đã ngắt", [4]],
    ["Xong lượt", [2]],
    ["Đã xong", [1]],
  ]);
});

test("chấm cam chỉ hiện khi có phiên đang chờ hoặc lỗi", () => {
  assert.equal(needsAttention([session(1, "running"), session(2, "stopped"), session(3, "exited")]), false);
  assert.equal(needsAttention([session(1, "waiting")]), true);
  assert.equal(needsAttention([session(1, "failed")]), true);
  assert.equal(needsAttention([session(1, "interrupted")]), false);
  assert.equal(isActive(session(1, "interrupted")), true);
});

test("cây có một phiên thì không ước đoán và giữ số tệp không hiện ở phiên đó", () => {
  const only = session(1, "running");
  const found = treeActivity(only, [only, session(2, "running", "/b")], [status([file("one.ts", 1), file("old.ts")], 2)]);
  assert.deepEqual(paths(found.files), ["one.ts"]);
  assert.equal(found.omitted, 2);
  assert.equal(found.isShared, false);
});

test("cây có hơn một phiên thì là ước đoán, tệp chung nằm ở cả hai và nêu phiên kia", () => {
  const both = [session(1, "running"), session(2, "exited")];
  const branches = [status([file("shared.ts", 1, 2), file("second.ts", 2)], 3)];
  const first = treeActivity(both[0]!, both, branches);
  assert.deepEqual(paths(first.files), ["shared.ts"]);
  assert.equal(first.isShared, true);
  assert.equal(first.omitted, 0);
  assert.deepEqual(paths(treeActivity(both[1]!, both, branches).files), ["shared.ts", "second.ts"]);
});

test("tệp không gán và số tệp không hiện của cây chung không bị mất", () => {
  const sessions = [session(1, "running"), session(2, "running"), session(3, "running", "/b")];
  const found = unassigned(sessions, [status([file("mine.ts"), file("one.ts", 1)], 3), status([file("x.ts", 3)], 4, "/b")]);
  assert.deepEqual(found.map(({ worktree, files, omitted }) => [worktree, paths(files), omitted]), [["/a", ["mine.ts"], 3]]);
});

test("lỗi đọc tệp nêu nguyên nhân sâu nhất", () => {
  assert.equal(problemOf({ code: "workspace_unreadable", message: "cannot list", hint: null, causes: ["git: index corrupt"] }), "git: index corrupt");
  assert.equal(problemOf({ code: "workspace_unreadable", message: "cannot list", hint: null, causes: [] }), "cannot list");
});
