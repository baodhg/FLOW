import assert from "node:assert/strict";
import { test } from "node:test";
import { setLanguage } from "./language.ts";
import { upstreamMark } from "./upstream.ts";

setLanguage("en");

const tree = { kind: "git" as const, branch: "feat/a", upstream: "origin/feat/a", is_upstream_gone: false, ahead: 0, behind: 0 };

test("nhánh lệch với upstream thì nêu số commit hai chiều và tên upstream", () => {
  assert.deepEqual(upstreamMark({ ...tree, ahead: 2, behind: 1 }, true), { text: "↑2 ↓1", tip: "origin/feat/a\n2 commits ahead\n1 commit behind", isQuiet: false });
  assert.equal(upstreamMark({ ...tree, ahead: 2 }, true)?.text, "↑2");
  assert.equal(upstreamMark(tree, true), undefined);
});

test("nhánh chưa đẩy ghi local, nhánh remote đã xoá ghi gone", () => {
  assert.deepEqual(upstreamMark({ ...tree, upstream: null }, true), { text: "local", tip: "No upstream", isQuiet: true });
  assert.deepEqual(upstreamMark({ ...tree, is_upstream_gone: true }, true), { text: "gone", tip: "origin/feat/a: gone", isQuiet: true });
});

test("repo không dùng remote, thư mục thường và detached HEAD thì không có dấu", () => {
  assert.equal(upstreamMark({ ...tree, upstream: null }, false), undefined);
  assert.equal(upstreamMark({ ...tree, kind: "folder", upstream: null }, true), undefined);
  assert.equal(upstreamMark({ ...tree, branch: null, upstream: null }, true), undefined);
});
