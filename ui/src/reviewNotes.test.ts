import assert from "node:assert/strict";
import { test } from "node:test";
import { removeComment, restoreComment, saveDraft } from "./reviewNotes.ts";
import type { Notes } from "./reviewNotes.ts";

const draft = (path: string, first: number, note: string, id?: number) => ({ path, side: "new" as const, first, last: first, quote: [], note, id });
const saved = (...drafts: ReturnType<typeof draft>[]) => drafts.reduce<Notes>((notes, item) => saveDraft({ ...notes, draft: item }), { comments: [] });
const seen = (notes: Notes) => notes.comments.map((item) => `${item.path}:${item.first} ${item.note}`);

test("nhận xét đã lưu xếp theo tệp rồi theo dòng, nháp được bỏ", () => {
  const notes = saved(draft("b.ts", 1, "ba"), draft("a.ts", 9, "hai"), draft("a.ts", 2, "một"));
  assert.deepEqual(seen(notes), ["a.ts:2 một", "a.ts:9 hai", "b.ts:1 ba"]);
  assert.equal(notes.draft, undefined);
  assert.equal(new Set(notes.comments.map((item) => item.id)).size, 3);
});

test("nháp trống không thành nhận xét", () => {
  const notes: Notes = { comments: [], draft: draft("a.ts", 1, "  ") };
  assert.equal(saveDraft(notes), notes);
});

test("sửa nhận xét thay đúng nhận xét cũ", () => {
  const notes = saved(draft("a.ts", 1, "cũ"));
  assert.deepEqual(seen(saveDraft({ ...notes, draft: { ...notes.comments[0]!, note: "mới" } })), ["a.ts:1 mới"]);
});

test("xoá rồi hoàn tác trả nhận xét về đúng chỗ", () => {
  const notes = saved(draft("a.ts", 1, "một"), draft("a.ts", 5, "hai"));
  const removed = removeComment(notes, notes.comments[0]!.id);
  assert.deepEqual(seen(removed), ["a.ts:5 hai"]);
  assert.deepEqual(seen(restoreComment(removed)), ["a.ts:1 một", "a.ts:5 hai"]);
});

test("nhận xét mới không lấy lại mã của nhận xét vừa xoá", () => {
  const notes = saved(draft("a.ts", 1, "một"));
  const next = saveDraft({ ...removeComment(notes, 1), draft: draft("a.ts", 2, "hai") });
  assert.notEqual(next.comments[0]!.id, 1);
});
