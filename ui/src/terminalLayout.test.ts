import assert from "node:assert/strict";
import { test } from "node:test";
import { NO_TABS, addTab, closePane, currentTab, isTabSet, panesOf, putTab, renamePane, selectPane, setRatio, splitPane, takeTab } from "./terminalLayout.ts";

const oneTab = addTab(NO_TABS, "a");
const nested = splitPane(splitPane(oneTab, "a", "row", "b"), "b", "column", "c");

test("chia một ô thì ô mới nằm sau và được chọn", () => {
  const tab = currentTab(nested)!;
  assert.deepEqual(tab.tree, { direction: "row", ratio: 0.5, first: "a", second: { direction: "column", ratio: 0.5, first: "b", second: "c" } });
  assert.equal(tab.active, "c");
});

test("đóng một ô thì ô bên cạnh lấy lại chỗ và được chọn", () => {
  const tab = currentTab(closePane(nested, "c"))!;
  assert.deepEqual(tab.tree, { direction: "row", ratio: 0.5, first: "a", second: "b" });
  assert.equal(tab.active, "b");
  assert.equal(currentTab(closePane(closePane(nested, "c"), "b"))!.tree, "a");
});

test("đóng ô không được chọn thì giữ nguyên ô đang chọn", () => {
  assert.equal(currentTab(closePane(nested, "a"))!.active, "c");
});

test("đóng ô cuối của một tab thì sang tab kế, hết tab thì trống", () => {
  const three = addTab(addTab(oneTab, "b"), "c");
  assert.equal(closePane(selectPane(three, "b"), "b").current, "c");
  assert.equal(closePane(three, "c").current, "b");
  assert.equal(closePane(three, "a").current, "c");
  assert.deepEqual(closePane(oneTab, "a"), NO_TABS);
});

test("chọn ô ở tab khác thì chuyển sang tab đó", () => {
  const two = addTab(nested, "d");
  assert.equal(selectPane(two, "a").current, "a");
  assert.equal(currentTab(selectPane(two, "a"))!.active, "a");
});

test("kéo vạch chỉ đổi tỉ lệ của đúng lần chia và không làm mất ô nào", () => {
  const tree = currentTab(setRatio(nested, "a", ["second"], 0.99))!.tree;
  assert.deepEqual(tree, { direction: "row", ratio: 0.5, first: "a", second: { direction: "column", ratio: 0.9, first: "b", second: "c" } });
});

test("mở lại shell thay đúng ô cũ tại chỗ", () => {
  const tab = currentTab(renamePane(nested, "c", "e"))!;
  assert.deepEqual(panesOf(tab.tree), ["a", "b", "e"]);
  assert.equal(tab.active, "e");
});

test("đưa một tab nhiều ô sang chỗ khác thì giữ nguyên các ô", () => {
  const two = addTab(nested, "d");
  const moved = nested.tabs[0]!;
  assert.deepEqual(takeTab(two, moved.id), addTab(NO_TABS, "d"));
  assert.deepEqual(putTab(NO_TABS, moved), nested);
});

test("chỉ nhận bộ tab đã lưu khi mọi ô và tab đang chọn còn khớp", () => {
  assert.ok(isTabSet(JSON.parse(JSON.stringify(nested))));
  assert.ok(isTabSet(NO_TABS));
  const [tab] = nested.tabs;
  for (const broken of [null, {}, { tabs: [tab], current: "x" }, { tabs: [{ ...tab, active: "x" }], current: tab!.id }, { tabs: [tab, tab], current: tab!.id }, { tabs: [], current: "a" }]) {
    assert.equal(isTabSet(broken), false, JSON.stringify(broken));
  }
});
