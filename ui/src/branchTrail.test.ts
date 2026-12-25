import assert from "node:assert/strict";
import { test } from "node:test";
import { baseName, compareModes, hasMoved, listedBranches, needsTrail, trailText, versionOf } from "./branchTrail.ts";
import type { BranchStatus, BranchStep, LabeledDiff } from "./core.ts";

const checkout = (from: string | null, to: string | null, commits = 0): BranchStep => ({ operation: "checkout", from_branch: from, to_branch: to, onto: null, commits_on_from: commits });
const rebase = (branch: string, onto: string | null, commits = 0): BranchStep => ({ operation: "rebase", from_branch: branch, to_branch: branch, onto, commits_on_from: commits });

function status(steps: BranchStep[], commits = 0, unrecognized = 0): BranchStatus {
  return {
    worktree: "/w/one",
    start: { branch: "main", head: "a" },
    current: { branch: "main", head: "b" },
    changed_files: 0,
    trail: { steps, current_branch_commits: commits, new_branches: [{ name: "feat/x", head: "c" }], changed_branches: [{ name: "old", head: "d" }], unrecognized_entries: unrecognized },
    error: null,
  };
}

test("dòng nhánh nối các lần đổi nhánh kèm số commit ở mỗi nhánh", () => {
  assert.equal(trailText(status([checkout("main", "feat/x"), checkout("feat/x", "main", 2)])), "main → feat/x (2) → main");
  assert.equal(trailText(status([], 3)), "main (3)");
  assert.equal(trailText(status([checkout("main", "feat/x")], -1)), "main → feat/x (−1)");
});

test("dòng nhánh có bước rebase kèm đích, và HEAD khi tách rời", () => {
  assert.equal(trailText(status([checkout("main", "feat/x"), rebase("feat/x", "main", 1)], 1)), "main → feat/x (1) → rebase lên main (1)");
  assert.equal(trailText(status([rebase("main", "0123456789012345678901234567890123456789")])), "main → rebase lên 0123456");
  assert.equal(trailText(status([rebase("main", null)])), "main → rebase");
  assert.equal(trailText(status([checkout("main", null)])), "main → HEAD");
});

test("checkout lại chính nhánh đang đứng không phải là đổi nhánh", () => {
  assert.equal(hasMoved(status([checkout("main", "main")])), false);
  assert.equal(trailText(status([checkout("main", "main")], 2)), "main (2)");
});

test("không đọc được lịch sử thì vẫn nêu nhánh đầu, nhánh hiện tại và cần hiện lỗi", () => {
  const broken: BranchStatus = { ...status([]), trail: null, current: { branch: "side", head: "b" }, error: { code: "workspace_unreadable", message: "no reflog", hint: null, causes: [] } };
  assert.equal(trailText(broken), "main → side");
  assert.equal(needsTrail(broken), true);
  assert.equal(trailText({ ...broken, start: null, current: null }), "");
  assert.equal(needsTrail(status([])), false);
  assert.equal(needsTrail(status([], 0, 2)), true);
});

test("nhánh mới đứng trước nhánh đã đổi", () => {
  assert.deepEqual(listedBranches(status([])), [{ name: "feat/x", isNew: true }, { name: "old", isNew: false }]);
});

test("diff chỉ đọc lại khi đúng thứ đang xem thay đổi", () => {
  const before = status([]);
  const after = { ...before, current: { branch: "main", head: "z" } };
  assert.notEqual(versionOf(before), versionOf(after));
  assert.equal(versionOf(before, "feat/x"), versionOf(after, "feat/x"));
});

test("chế độ diff theo cái đang xem: chưa có agent thì không có lúc bắt đầu, nhánh thì không có chưa commit", () => {
  assert.deepEqual(compareModes(true), ["since_start", "against_base", "uncommitted"]);
  assert.deepEqual(compareModes(false), ["against_base", "uncommitted"]);
  assert.deepEqual(compareModes(true, "feat/x"), ["since_start", "against_base"]);
});

test("tên gốc so sánh nói rõ khi phải lùi về merge-base", () => {
  const report = { base_branch: "start_point" } as LabeledDiff["report"];
  assert.equal(baseName({ mode: "since_start", fallback_reason: null, start_point_is_ancestor: true, report }), "lúc bắt đầu");
  assert.equal(baseName({ mode: "since_start", fallback_reason: "x", start_point_is_ancestor: false, report }), "merge-base");
  assert.equal(baseName({ mode: "against_base", fallback_reason: null, start_point_is_ancestor: null, report: { ...report, base_branch: "main" } }), "main");
});
