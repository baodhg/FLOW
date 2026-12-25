import assert from "node:assert/strict";
import { test } from "node:test";
import { sessionMenu, tabMenu, treeMenu } from "./contextMenus.ts";

const ids = (items: { id: string }[]) => items.map(({ id }) => id);
const off = (items: { id: string; disabled?: boolean }[]) => items.filter(({ disabled }) => disabled).map(({ id }) => id);

test("menu tab: đóng trước, chia nhóm sau, cuối cùng là thao tác riêng của loại tab", () => {
  const items = tabMenu({ kind: "file", isPreview: true, hasOthers: true, hasRight: false, isRunning: false });
  assert.deepEqual(ids(items), ["close", "close-others", "close-right", "close-tree", "split-row", "split-column", "keep", "copy-path", "copy-relative"]);
  assert.deepEqual(off(items), ["close-right"]);
  assert.equal(items.find(({ id }) => id === "close-right")?.tip, "Không có tab bên phải");
  assert.deepEqual(items.filter(({ startsGroup }) => startsGroup).map(({ id }) => id), ["split-row", "keep"]);
});

test("menu tab agent: chỉ dừng được agent đang chạy, và không bao giờ quá 10 mục", () => {
  const stopped = tabMenu({ kind: "agent", isPreview: false, hasOthers: false, hasRight: false, isRunning: false });
  assert.deepEqual(off(stopped), ["close-others", "close-right", "stop"]);
  for (const kind of ["agent", "command", "diff", "file", "terminal"] as const) assert.ok(tabMenu({ kind, isPreview: true, hasOthers: true, hasRight: true, isRunning: true }).length <= 10);
});


test("menu cây: chỉ tắt đóng tab khi cây không còn tab", () => {
  assert.deepEqual(off(treeMenu({ hasTabs: false, hasBranch: true })), ["close-tree"]);
  assert.deepEqual(off(treeMenu({ hasTabs: true, hasBranch: true })), []);
  assert.equal(treeMenu({ hasTabs: true, hasBranch: false }).find(({ id }) => id === "copy-branch")?.tip, "Worktree không có nhánh hiện tại");
});

test("menu phiên: agent đang chạy thì phải dừng trước khi bỏ khỏi danh sách", () => {
  assert.deepEqual(off(sessionMenu({ isRunning: true })), ["forget"]);
  assert.deepEqual(off(sessionMenu({ isRunning: false })), ["stop"]);
});
