import assert from "node:assert/strict";
import { test } from "node:test";
import type { WorktreeList } from "./core.ts";
import { isListStale, rereadUnsettled, restAfter, shareWatch } from "./changeWatch.ts";

test("nhiều khung cùng cây dùng chung một lượt theo dõi và chỉ báo khi mã đổi", () => {
  const told: string[] = [];
  const receive = new Map<string, (revision: string) => void>();
  let stopped = 0;
  const watch = shareWatch((worktree, send) => { receive.set(worktree, send); return () => { stopped += 1; receive.delete(worktree); }; });
  const leavePanel = watch("a", () => told.push("bảng"));
  const leaveDialog = watch("a", () => told.push("hộp"));
  const leaveOther = watch("b", () => told.push("cây khác"));
  assert.equal(receive.size, 2);
  receive.get("a")!("1");
  receive.get("a")!("1");
  assert.deepEqual(told, []);
  receive.get("a")!("2");
  assert.deepEqual(told, ["bảng", "hộp"]);
  leaveDialog();
  receive.get("a")!("3");
  assert.deepEqual(told, ["bảng", "hộp", "bảng"]);
  assert.equal(stopped, 0);
  leavePanel();
  leaveOther();
  assert.equal(stopped, 2);
  watch("a", () => told.push("mở lại"));
  receive.get("a")!("4");
  assert.equal(told.length, 3);
});

const list = (branch: string): WorktreeList => ({ worktrees: [{ kind: "git", id: ".", path: "/w", repository: "w", base_branch: "main", branch, changed: 0, untracked: 0 }], unreadable: [], skipped: 0 });

test("danh sách worktree vừa đọc khác bản đang hiện thì mới tải lại, đang tải thì chờ", () => {
  assert.equal(isListStale(list("main"), { data: list("main"), isBusy: false }), false);
  assert.equal(isListStale(list("feat/a"), { data: list("main"), isBusy: false }), true);
  assert.equal(isListStale(list("feat/a"), { data: list("main"), isBusy: true }), false);
  assert.equal(isListStale(list("main"), { isBusy: false }), true);
});

test("đọc càng lâu thì nghỉ càng lâu để không chiếm quá một phần hai mươi thời gian", () => {
  assert.equal(restAfter(50), 3000);
  assert.equal(restAfter(400), 8000);
});

test("danh sách đọc lúc tệp còn đổi thì tự đọc lại, trừ khi đang đọc hoặc cửa sổ bị ẩn", (context) => {
  context.mock.timers.enable({ apis: ["setInterval"] });
  let reloads = 0;
  let isShown = true;
  const reread = (is_settled: boolean, isBusy = false) => rereadUnsettled({ data: { is_settled }, isBusy }, () => isShown, () => (reloads += 1));
  assert.equal(reread(true), undefined);
  assert.equal(reread(false, true), undefined);
  assert.equal(rereadUnsettled({ isBusy: false }, () => true, () => (reloads += 1)), undefined);
  const stop = reread(false)!;
  isShown = false;
  context.mock.timers.tick(2000);
  assert.equal(reloads, 0);
  isShown = true;
  context.mock.timers.tick(2000);
  assert.equal(reloads, 1);
  stop();
  context.mock.timers.tick(4000);
  assert.equal(reloads, 1);
});
