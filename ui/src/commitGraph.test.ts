import assert from "node:assert/strict";
import { test } from "node:test";
import { commitGraph } from "./commitGraph.ts";

const graph = (...commits: [string, ...string[]][]) => commitGraph(commits.map(([id, ...parents]) => ({ id, parents })));

test("lịch sử thẳng nằm một làn", () => {
  assert.deepEqual(graph(["b", "a"], ["a"]), [
    { lane: 0, width: 1, edges: [{ from: 0, to: 0, part: "bottom" }] },
    { lane: 0, width: 1, edges: [{ from: 0, to: 0, part: "top" }] },
  ]);
});

test("merge tách làn thứ hai rồi hai làn gặp lại ở gốc chung", () => {
  const rows = graph(["m", "c", "b"], ["c", "a"], ["b", "a"], ["a"]);
  assert.deepEqual(rows.map(({ lane, width }) => [lane, width]), [[0, 2], [0, 2], [1, 2], [0, 1]]);
  assert.deepEqual(rows[0]!.edges, [{ from: 0, to: 0, part: "bottom" }, { from: 0, to: 1, part: "bottom" }]);
  assert.deepEqual(rows[2]!.edges, [{ from: 0, to: 0, part: "through" }, { from: 1, to: 1, part: "top" }, { from: 1, to: 0, part: "bottom" }]);
});

test("nhánh chưa ai trỏ tới lấy làn trống đầu tiên", () => {
  const rows = graph(["x", "a"], ["y", "a"], ["z", "a"], ["a"], ["q"]);
  assert.deepEqual(rows.map(({ lane }) => lane), [0, 1, 1, 0, 0]);
});
