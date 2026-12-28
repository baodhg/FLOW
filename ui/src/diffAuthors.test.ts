import assert from "node:assert/strict";
import { test } from "node:test";
import { authorsOf, blocksOf, journalRows } from "./diffAuthors.ts";
import type { DiffRow } from "./kit/diffRows.ts";

const row = (kind: DiffRow["kind"], line: number, text: string, hunk = 0): DiffRow =>
  ({ kind, hunk, text, ...(kind === "removed" ? { oldNumber: line } : { newNumber: line }) });

const rows = [
  row("context", 1, "một"),
  row("removed", 2, "hai"),
  row("added", 2, "của một"),
  row("added", 3, "của hai"),
  row("added", 4, "shell"),
  row("context", 5, "năm"),
  row("added", 6, "của một nữa"),
  row("added", 20, "của một", 1),
];
const files = [
  { id: 1, removed: [[2, "hai"]] as [number, string][], added: [[2, "của một"], [6, "của một nữa"]] as [number, string][] },
  { id: 2, removed: [], added: [[3, "của hai"]] as [number, string][] },
];

test("mỗi dòng đổi thuộc đúng phiên, dòng không có trong nhật ký thì chưa rõ tác giả", () => {
  const { owners, counts } = authorsOf(rows, files);
  assert.deepEqual([...owners], [[1, 1], [2, 1], [3, 2], [6, 1]]);
  assert.deepEqual(counts.get(1), { added: 2, removed: 1 });
  assert.deepEqual(counts.get(2), { added: 1, removed: 0 });
  assert.deepEqual(counts.get(undefined), { added: 2, removed: 0 });
});

test("cùng nội dung nhưng khác số dòng thì không nhận nhầm", () => {
  assert.equal(authorsOf([row("added", 9, "của một")], files).owners.size, 0);
  assert.equal(authorsOf([row("removed", 2, "của một")], files).owners.size, 0);
});

test("nhảy qua từng cụm dòng của phiên đang xem, tách theo khối Git", () => {
  const { owners } = authorsOf(rows, files);
  assert.deepEqual(blocksOf(rows, (index) => owners.get(index) === 1), [{ first: 1, last: 2 }, { first: 6, last: 6 }]);
  assert.deepEqual(blocksOf(rows, () => true), [{ first: 1, last: 4 }, { first: 6, last: 6 }, { first: 7, last: 7 }]);
});

test("hai phiên sửa xen kẽ trong một cụm thì vẫn là một bước nhảy", () => {
  const mixed = [row("removed", 1, "a"), row("removed", 2, "b"), row("added", 1, "A"), row("added", 2, "B")];
  assert.deepEqual(blocksOf(mixed, (index) => index % 2 === 0), [{ first: 0, last: 2 }]);
});

test("không đọc được Git thì vẫn dựng được các dòng trong nhật ký", () => {
  assert.deepEqual(journalRows(files[0]!).map(({ kind, oldNumber, newNumber }) => [kind, oldNumber ?? newNumber]), [["removed", 2], ["added", 2], ["added", 6]]);
});

test("dòng xoá lệch số vì đã commit trước đó vẫn về đúng phiên khi cùng khối, còn dòng trùng chữ thì không đoán", () => {
  const authored = [{ id: 1, removed: [[9, "cũ"], [30, "}"], [40, "xa"]] as [number, string][], added: [[4, "mới"]] as [number, string][] }];
  const shifted = [row("removed", 4, "cũ"), row("removed", 5, "}"), row("added", 4, "mới"), row("context", 6, ""), row("removed", 7, "}"), row("context", 8, ""), row("removed", 12, "xa")];
  assert.deepEqual([...authorsOf(shifted, authored).owners].sort(), [[0, 1], [2, 1]]);
});
