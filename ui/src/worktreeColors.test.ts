import assert from "node:assert/strict";
import { test } from "node:test";
import { colorOf, crowdedOf, runsOf } from "./worktreeColors.ts";

test("mỗi cây một màu theo thứ tự trong danh sách, quay vòng sau sáu màu", () => {
  const order = [".", "a", "b", "c", "d", "e", "f"];
  assert.deepEqual(order.map((id) => colorOf(id, order)), [1, 2, 3, 4, 5, 6, 1]);
});

test("cây không có trong danh sách vẫn có màu ổn định theo mã", () => {
  assert.equal(colorOf("lạ", ["a"]), colorOf("lạ", ["a"]));
  assert.ok(colorOf("lạ", []) >= 1 && colorOf("lạ", []) <= 6);
});

test("gom các tab liền nhau cùng cây thành một nhóm, giữ vị trí gốc", () => {
  const tabs = [{ tree: "a" }, { tree: "a" }, { tree: "b" }, { tree: "a" }];
  assert.deepEqual(
    runsOf(tabs, ({ tree }) => tree).map(({ key, items }) => [key, items.map(({ index }) => index)]),
    [["a", [0, 1]], ["b", [2]], ["a", [3]]],
  );
  assert.deepEqual(runsOf([], () => ""), []);
});

test("chỉ gom nhóm worktree có từ hai agent trở lên, tab khác không tính", () => {
  const tabs = [
    { tree: "a", isAgent: true },
    { tree: "a", isAgent: false },
    { tree: "b", isAgent: true },
    { tree: "a", isAgent: true },
    { tree: "c", isAgent: false },
    { tree: "c", isAgent: false },
  ];
  assert.deepEqual([...crowdedOf(tabs, ({ tree }) => tree, ({ isAgent }) => isAgent)], ["a"]);
  assert.deepEqual([...crowdedOf([], () => "", () => true)], []);
});
