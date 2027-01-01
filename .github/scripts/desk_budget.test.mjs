import assert from "node:assert/strict";
import { test } from "node:test";
import { best, compared, middle, readings, regressions } from "./desk_budget.mjs";

test("đọc số đo từ đầu ra của test, kể cả khi dòng có tên test đứng trước", () => {
  const output = "running 1 test\nbudget worktrees-4 cpu_ms_per_edit=80 shown_p50_ms=486\ntest a ... budget git-config-200 entries=200\nok\n";
  assert.deepEqual(readings(output), { "worktrees-4 cpu_ms_per_edit": 80, "worktrees-4 shown_p50_ms": 486, "git-config-200 entries": 200 });
});

test("bản mới lấy lượt tốt nhất, mốc lấy lượt giữa, chỉ so các số ổn định", () => {
  const runs = [{ "a cpu_ms_per_edit": 90, "a diff_p95_ms": 9 }, { "a cpu_ms_per_edit": 80, "a diff_p95_ms": 30 }, { "a cpu_ms_per_edit": 85, "a diff_p95_ms": 20 }];
  const values = best(runs);
  assert.deepEqual(values, { "a cpu_ms_per_edit": 80, "a diff_p95_ms": 9 });
  assert.deepEqual(middle(runs), { "a cpu_ms_per_edit": 85, "a diff_p95_ms": 20 });
  assert.deepEqual(compared(values), { "a cpu_ms_per_edit": 80 });
});

test("tăng quá 10% hoặc thiếu số đo thì nêu tên, đúng 10% thì đạt", () => {
  assert.deepEqual(regressions({ a: 100, b: 100, c: 100 }, { a: 110, b: 111 }), ["b went from 100 to 111", "c was not measured"]);
});
