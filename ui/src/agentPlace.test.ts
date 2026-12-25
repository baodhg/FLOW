import assert from "node:assert/strict";
import { test } from "node:test";
import { planOf } from "./agentPlace.ts";

const repo = { path: "/code/flow", branch: "main", kind: "git" as const };
const folder = { path: "/Users/me/CastrolMobility", branch: null, kind: "folder" as const };

test("worktree mới: thư mục và nhánh agent/<tên> tách từ nhánh đang chọn", () => {
  assert.deepEqual(planOf({ worktree: repo, kind: "new_worktree", name: "tab-groups", directory: "/code/flow-worktrees", sharing: ["claude"] }), {
    kind: "new_worktree",
    path: "/code/flow-worktrees/tab-groups",
    branch: "agent/tab-groups",
    base: "main",
    sharing: [],
  });
});

test("chạy tại đây trong repo: giữ nhánh hiện có và nêu agent đang dùng chung", () => {
  assert.deepEqual(planOf({ worktree: repo, kind: "here", name: "x", directory: "/code/flow-worktrees", sharing: ["claude"] }), {
    kind: "here",
    path: "/code/flow",
    branch: "main",
    base: null,
    sharing: ["claude"],
  });
});

test("thư mục không git luôn chạy tại chỗ, kể cả khi chọn worktree mới", () => {
  assert.deepEqual(planOf({ worktree: folder, kind: "new_worktree", name: "x", directory: undefined, sharing: ["claude", "codex"] }), {
    kind: "here",
    path: "/Users/me/CastrolMobility",
    branch: null,
    base: null,
    sharing: ["claude", "codex"],
  });
});

test("chưa chọn thư mục chứa worktree thì chưa có đường dẫn", () => {
  assert.equal(planOf({ worktree: repo, kind: "new_worktree", name: "x", directory: undefined, sharing: [] }).path, null);
});
