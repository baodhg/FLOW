import assert from "node:assert/strict";
import { test } from "node:test";
import { conflictRequest, headline, solutionOf, takenSource, takenText } from "./conflicts.ts";
import type { ConflictHunk, ShownConflicts } from "./core.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const hunk = (current: string[], incoming: string[]): ConflictHunk => ({ before: ["a"], current: { first_line: 2, lines: current }, incoming: { first_line: 2, lines: incoming }, after: ["z"], redacted_lines: 0 });
const list: ShownConflicts = { operation: "merge", current: { branch: "m/two", commit: "0b8cb97aaaa" }, incoming: { branch: "m/one", commit: "07460bdaaaa" }, files: [], agents: {} };

test("kết quả theo bên đã chọn, chưa chọn thì trống", () => {
  const one = hunk(["m HAI"], ["m MOT", "n"]);
  assert.equal(takenText(one, undefined), "");
  assert.equal(takenText(one, { kind: "current" }), "m HAI");
  assert.equal(takenText(one, { kind: "both" }), "m HAI\nm MOT\nn");
  assert.equal(takenText(one, { kind: "text", text: "tự gõ" }), "tự gõ");
});

test("kết quả nhớ dòng đến từ bên nào", () => {
  const one = hunk(["a", "b"], ["c"]);
  assert.equal(takenSource(one, undefined), undefined);
  assert.equal(takenSource(one, { kind: "incoming" }), "incoming");
  assert.equal(takenSource(one, { kind: "both" }), "both");
  assert.equal(takenSource(hunk([], ["c"]), { kind: "both" }), "incoming");
  assert.equal(takenSource(hunk(["a"], []), { kind: "both" }), "current");
  assert.equal(takenSource(one, { kind: "text", text: "a" }), "text");
});

test("chỉ gửi khi mọi khối đã chọn", () => {
  assert.equal(solutionOf(2, [{ kind: "current" }]), undefined);
  assert.equal(solutionOf(2, [undefined, { kind: "current" }]), undefined);
  assert.deepEqual(solutionOf(1, [{ kind: "both" }]), { kind: "hunks", takes: [{ kind: "both" }] });
  assert.deepEqual(solutionOf(0, []), { kind: "hunks", takes: [] });
});

test("tiêu đề nêu bên đưa vào và bên nhận, kể cả khi thiếu tên nhánh", () => {
  assert.deepEqual(headline(list), { name: "Merge", from: "m/one", to: "m/two" });
  assert.deepEqual(headline({ ...list, operation: "cherry_pick", incoming: { branch: null, commit: "07460bdaaaa" } }), { name: "Cherry-pick", from: "07460bd", to: "m/two" });
  assert.deepEqual(headline({ ...list, operation: null, incoming: { branch: null, commit: null } }), { name: "Stash", from: "stash", to: "m/two" });
});

test("yêu cầu giao cho agent nêu tệp, hai bên và không tự commit", () => {
  const text = conflictRequest(list, ["api.ts"]);
  assert.match(text, /api\.ts/);
  assert.match(text, /m\/two \(0b8cb97\)/);
  assert.match(text, /m\/one \(07460bd\)/);
  assert.match(text, /Không commit/);
});
