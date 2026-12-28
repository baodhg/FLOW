import assert from "node:assert/strict";
import { test } from "node:test";
import type { DiffFile, DiffLine } from "./core.ts";
import { UNKNOWN, fitsFile, reveal, unfold } from "./expandDiff.ts";

const TOTAL = 100;
const now = Array.from({ length: TOTAL }, (_, index) => `dòng ${index + 1}`);
const context = (first: number, last: number, offset: number): DiffLine[] =>
  Array.from({ length: last - first + 1 }, (_, index) => ({ kind: " ", old_line: first + index + offset, new_line: first + index, text: now[first + index - 1]! }));
const added = (number: number): DiffLine => ({ kind: "+", old_line: null, new_line: number, text: now[number - 1]! });
const file: DiffFile = {
  path: "a.ts", status: "modified", old_path: null,
  hunks: [
    { header: "@@ -7,6 +7,7 @@", lines: [...context(7, 9, 0), added(10), ...context(11, 13, -1)] },
    { header: "@@ -57,6 +58,7 @@", lines: [...context(58, 60, -1), added(61), ...context(62, 64, -2)] },
  ],
};
const start = { lines: now, opened: new Set<number>() };
const headers = (expansion = start) => unfold(file, expansion).file.hunks.map(({ header }) => header);

test("chưa mở thì giữ nguyên diff và nêu số dòng ẩn, cuối tệp chưa biết", () => {
  const shown = unfold(file, undefined);
  assert.equal(shown.file, file);
  assert.deepEqual(shown.hidden, [6, 44, UNKNOWN]);
  assert.deepEqual(unfold(file, start).hidden, [6, 44, 36]);
  assert.deepEqual(headers(), ["@@ -7,6 +7,7 @@", "@@ -57,6 +58,7 @@"]);
});

test("mở lên, mở xuống và mở hết thì đúng số dòng hai phía, khối liền nhau gộp lại", () => {
  const up = reveal(file, start, 1, "up");
  assert.deepEqual(unfold(file, up).hidden, [6, 24, 36]);
  assert.deepEqual(headers(up), ["@@ -7,6 +7,7 @@", "@@ -37,26 +38,27 @@"]);
  const first = unfold(file, up).file.hunks[1]!.lines[0]!;
  assert.deepEqual([first.old_line, first.new_line, first.text], [37, 38, "dòng 38"]);
  const down = reveal(file, up, 1, "down");
  assert.deepEqual(unfold(file, down).hidden, [6, 4, 36]);
  const joined = reveal(file, down, 1, "all");
  assert.deepEqual(unfold(file, joined).hidden, [6, 36]);
  assert.deepEqual(headers(joined), ["@@ -7,56 +7,58 @@"]);
  const whole = reveal(file, reveal(file, joined, 0, "all"), 1, "all");
  assert.deepEqual(headers(whole), ["@@ -1,98 +1,100 @@"]);
  assert.deepEqual(unfold(file, whole).hidden, [0, 0]);
});

test("khối cuối thiếu ngữ cảnh là đã hết tệp; tệp mới hoặc bị xoá không có phần ẩn", () => {
  const short = { ...file, hunks: [{ header: "@@ -1,2 +1,3 @@", lines: [added(1), ...context(2, 3, -1)] }] };
  assert.deepEqual(unfold(short, undefined).hidden, [0, 0]);
  assert.deepEqual(unfold({ ...file, status: "added" }, undefined).hidden, []);
});

test("khối chỉ xoá ở chỗ không còn dòng nào vẫn tính đúng vị trí", () => {
  const gone: DiffFile = { ...file, hunks: [{ header: "@@ -3,1 +2,0 @@", lines: [{ kind: "-", old_line: 3, new_line: null, text: "bỏ" }] }] };
  assert.deepEqual(unfold(gone, { lines: now.slice(0, 4), opened: new Set() }).hidden, [2, 2]);
});

test("bản tệp khác với diff thì nhận ra, dòng đã che thì bỏ qua", () => {
  assert.equal(fitsFile(file, now), true);
  assert.equal(fitsFile(file, now.with(9, "[redacted]")), true);
  assert.equal(fitsFile(file, now.with(9, "khác")), false);
  assert.equal(fitsFile(file, now.slice(0, 60)), false);
});
