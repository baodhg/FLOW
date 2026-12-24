import assert from "node:assert/strict";
import { test } from "node:test";
import { columnsOf, markChanges, sideBySide } from "./diffRows.ts";
import type { DiffRow } from "./diffRows.ts";

const row = (kind: DiffRow["kind"], text: string | null, hunk = 0): DiffRow => ({ kind, hunk, text });
const marked = (rows: DiffRow[]) => markChanges(rows).map((item) => (item.marks ?? []).map(([start, end]) => item.text!.slice(start, end)));

test("chỉ đánh dấu phần chữ đổi giữa dòng xoá và dòng thêm cùng cặp", () => {
  assert.deepEqual(marked([row("removed", "const age = 3600;"), row("added", "const age = 30 * 60;")]), [["3600"], ["30 * 60"]]);
});

test("hai dòng gần như khác hẳn thì không đánh dấu từng mẩu", () => {
  assert.deepEqual(marked([row("removed", "for (const item of items) {"), row("added", "return total;")]), [[], []]);
});

test("dòng bị che và dòng không có cặp thì không đánh dấu", () => {
  assert.deepEqual(marked([row("removed", null), row("added", "const a = 1;"), row("added", "const b = 1;")]), [[], [], []]);
});

test("dòng rất dài không làm treo giao diện và không bị đánh dấu", () => {
  const long = "a b ".repeat(5000);
  assert.deepEqual(marked([row("removed", long), row("added", `${long}c`)]), [[], []]);
});

test("xem hai bên đặt dòng xoá và dòng thêm cạnh nhau, thiếu thì để trống", () => {
  const rows = [row("context", "a"), row("removed", "b"), row("removed", "c"), row("added", "d"), row("context", "e"), row("added", "f", 1)];
  assert.deepEqual(sideBySide(rows), [
    { left: 0, right: 0 },
    { left: 1, right: 3 },
    { left: 2, right: undefined },
    { left: 4, right: 4 },
    { left: undefined, right: 5 },
  ]);
});

test("bề rộng một dòng tính theo cột chữ, kể cả tab, dấu tiếng Việt và chữ rộng", () => {
  assert.equal(columnsOf("const a = 1;"), 12);
  assert.equal(columnsOf("\ta\tb"), 17);
  assert.equal(columnsOf("đăng nhập".normalize("NFD")), 9);
  assert.equal(columnsOf("漢字a"), 5);
});
