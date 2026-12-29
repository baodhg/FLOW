import assert from "node:assert/strict";
import { test } from "node:test";
import type { Branches } from "./core.ts";
import { afterUndo, branchOptions, moreText, outgoingCount, pushPlace, remotePlace, restoreOf, sendTo } from "./gitBranches.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const branches: Branches = {
  local: ["main", "feat/login", "agent/one"].map((name) => ({ name, commit: `tip-${name}`, upstream: null, worktree: name === "agent/one" ? "/w/one" : null, committed_at: 0 })),
  remote: ["origin/main", "origin/fix/a"].map((name) => ({ name, commit: `tip-${name}` })),
  stashes: [],
  push_target: null,
  outgoing: null,
};
const labels = (purpose: "switch" | "merge" | "rebase", query = "") => branchOptions(branches, "main", purpose, query).map(({ label }) => label);

test("đổi nhánh: bỏ nhánh đang đứng, nêu cây đang giữ nhánh và tạo nhánh theo dõi từ remote", () => {
  assert.deepEqual(labels("switch"), ["feat/login", "agent/one", "origin/fix/a"]);
  const options = branchOptions(branches, "main", "switch", "");
  assert.equal(options[1]!.heldBy, "/w/one");
  assert.deepEqual(options[2]!.action, { kind: "create_branch", name: "fix/a", from: "origin/fix/a" });
});

test("gõ tên chưa có thì tạo được nhánh mới, tên đã có thì không", () => {
  assert.deepEqual(branchOptions(branches, "main", "switch", "feat/x"), [{ key: "new:", label: "feat/x", isNew: true, action: { kind: "create_branch", name: "feat/x", from: null } }]);
  assert.deepEqual(labels("switch", "feat/login"), ["feat/login"]);
  assert.deepEqual(labels("switch", "feat log"), ["feat/login"]);
  assert.deepEqual(labels("switch", "main"), []);
});

test("merge và rebase chọn được cả nhánh remote và nhánh ở cây khác", () => {
  assert.deepEqual(labels("merge"), ["feat/login", "agent/one", "origin/main", "origin/fix/a"]);
  assert.equal(branchOptions(branches, "main", "merge", "one")[0]!.heldBy, undefined);
  assert.deepEqual(branchOptions(branches, "main", "rebase", "origin/main")[0]!.action, { kind: "rebase", onto: "origin/main", commit: "tip-origin/main" });
  assert.deepEqual(labels("merge", "không có"), []);
  assert.deepEqual(branchOptions(branches, "main", "merge", "login")[0]!.action, { kind: "merge", branch: "feat/login", commit: "tip-feat/login" });
  assert.deepEqual(branchOptions(branches, "main", "merge", "login")[0]!.commit, "tip-feat/login");
  assert.equal(branchOptions(branches, "main", "switch", "login")[0]!.commit, undefined);
});

test("xoá nhánh chỉ chọn nhánh cục bộ khác nhánh đang đứng, nhánh cây khác giữ thì khoá", () => {
  const options = branchOptions(branches, "main", "delete", "");
  assert.deepEqual(options.map(({ label, heldBy }) => [label, heldBy]), [["feat/login", undefined], ["agent/one", "/w/one"]]);
  assert.deepEqual(options[0]!.action, { kind: "delete_branch", branch: "feat/login", commit: "tip-feat/login", loses_commits: false });
});

test("xoá nhánh và xoá stash có việc khôi phục kèm tên, việc khác thì không", () => {
  const all: Branches = { ...branches, local: [{ ...branches.local[1]!, upstream: "origin/x" }], stashes: [{ commit: "s1", message: "On main: để dành", created_at: 0 }] };
  assert.deepEqual(restoreOf({ kind: "delete_branch", branch: "feat/login", commit: "tip-feat/login", loses_commits: true }, all), { label: "nhánh feat/login", action: { kind: "restore_branch", branch: "feat/login", commit: "tip-feat/login", upstream: "origin/x" } });
  assert.deepEqual(restoreOf({ kind: "drop_stash", commit: "s1" }, all), { label: "stash để dành", action: { kind: "restore_stash", commit: "s1", message: "On main: để dành" } });
  assert.equal(restoreOf({ kind: "push", branch: "main", commit: "tip", to: [] }, all), undefined);
});

test("nơi nhận hiện máy chủ và repo", () => {
  assert.equal(remotePlace("https://github.com/baodhg/FLOW.git"), "github.com/baodhg/FLOW");
  assert.equal(remotePlace("git@github.com:baodhg/FLOW.git"), "github.com/baodhg/FLOW");
  assert.equal(remotePlace("ssh://git@host:22/a/b.git"), "host:22/a/b");
  assert.equal(remotePlace("/tmp/remote.git"), "/tmp/remote");
});

test("push nêu mọi nơi nhận và gửi lại đúng các địa chỉ đã hiện", () => {
  const target = { remote: "origin", addresses: ["git@github.com:o/r.git", "https://gitlab.com/o/r.git"], fetch_address: "https://github.com/o/r.git" };
  assert.equal(pushPlace(target), "github.com/o/r, gitlab.com/o/r");
  const outgoing = { branch: "feat/x", commit: "b2", commits: [{ id: "b2", subject: "hai" }, { id: "a1", subject: "một" }], omitted: 3 };
  assert.deepEqual(sendTo("push", { push_target: target, outgoing }), { kind: "push", branch: "feat/x", commit: "b2", to: target.addresses });
  assert.deepEqual(sendTo("sync", { push_target: target, outgoing }, { branch: "feat/x", commit: "c3" }), { kind: "sync", branch: "feat/x", commit: "c3", to: target.addresses });
  assert.equal(sendTo("sync", { push_target: null, outgoing }), undefined);
  assert.equal(sendTo("push", { push_target: target, outgoing: null }), undefined);
  assert.equal(outgoingCount({ outgoing }), 5);
});

test("nhánh có commit mới sau khi chọn thì nêu tên nhánh và số commit chưa lấy", () => {
  assert.equal(moreText({ kind: "merge", branch: "agent/one", commit: "a" }, 2), "Chỉ lấy tới commit đã hiện: agent/one có 2 commit mới hơn.");
  assert.equal(moreText({ kind: "rebase", onto: "main", commit: "a" }, 1), "Chỉ lấy tới commit đã hiện: main có 1 commit mới hơn.");
  assert.match(moreText({ kind: "sync", branch: "main", commit: "a", to: [] }, 1), /chưa push/);
});

test("hoàn tác còn sót tệp thì nêu lý do, giữ tệp đó lại và nhường lượt cho lần bỏ trước", () => {
  const earlier = { id: 1, paths: ["src/x.ts"] };
  const last = { id: 2, paths: ["src/a.ts", "src/b.ts", "src/c.ts"] };
  const left = [{ path: "src/b.ts", reason: "src/b.ts changed after the discard" }];
  assert.deepEqual(afterUndo([earlier, last], []), { undoables: [earlier] });
  assert.deepEqual(afterUndo([earlier, last], left), {
    undoables: [{ id: 2, paths: ["src/b.ts"] }, earlier],
    notice: "Đã trả lại 2 tệp. src/b.ts changed after the discard",
  });
  assert.deepEqual(afterUndo([{ id: 2, paths: ["src/b.ts"] }], left), {
    undoables: [{ id: 2, paths: ["src/b.ts"] }],
    notice: "src/b.ts changed after the discard",
  });
});
