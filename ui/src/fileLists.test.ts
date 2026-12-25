import assert from "node:assert/strict";
import { test } from "node:test";
import type { FileList } from "./core.ts";
import { FileLists } from "./fileLists.ts";

function bench() {
  const asked: { worktree: string; answer: (paths: string[]) => void; refuse: (reason: string) => void }[] = [];
  const lists = new FileLists(
    (worktree) => new Promise<FileList>((resolve, reject) => asked.push({ worktree, answer: (paths) => resolve({ paths, omitted: {}, capped: 0 }), refuse: (reason) => reject(new Error(reason)) })),
    () => undefined,
  );
  const names = () => [...lists.entries].map(([worktree, { files }]) => `${worktree}:${files?.map(({ path }) => path).join()}`);
  return { lists, asked, names };
}
const settled = () => new Promise((resolve) => setImmediate(resolve));

test("đọc lần lượt từng cây, hiện dần, không đọc lại khi bảng còn mở", async () => {
  const { lists, asked, names } = bench();
  lists.want("/repo", ["one", "two"]);
  assert.deepEqual(asked.map(({ worktree }) => worktree), ["one"]);
  asked[0]!.answer(["a.ts"]);
  await settled();
  assert.deepEqual(names(), ["one:a.ts"]);
  asked[1]!.answer(["b.ts"]);
  await settled();
  assert.deepEqual(names(), ["one:a.ts", "two:b.ts"]);
  lists.want("/repo", ["two"]);
  assert.equal(asked.length, 2);
  assert.deepEqual(names(), ["two:b.ts"]);
});

test("đổi cây thì bỏ kết quả của cây cũ, kể cả kết quả về muộn", async () => {
  const { lists, asked, names } = bench();
  lists.want("/repo", ["one"]);
  lists.want("/repo", ["two"]);
  asked[1]!.answer(["b.ts"]);
  asked[0]!.answer(["a.ts"]);
  await settled();
  assert.deepEqual(names(), ["two:b.ts"]);
  lists.want("/other", ["two"]);
  assert.deepEqual(names(), []);
  assert.equal(asked.length, 3);
});

test("mở lại bảng thì hiện ngay danh sách đang giữ rồi thay bằng danh sách mới", async () => {
  const { lists, asked, names } = bench();
  lists.want("/repo", ["one"]);
  asked[0]!.answer(["a.ts"]);
  await settled();
  lists.rest();
  lists.want("/repo", ["one"]);
  assert.deepEqual(names(), ["one:a.ts"]);
  asked[1]!.answer(["b.ts"]);
  await settled();
  assert.deepEqual(names(), ["one:b.ts"]);
});

test("cây đọc lỗi thì giữ nguyên nhân và vẫn đọc cây kế", async () => {
  const { lists, asked } = bench();
  lists.want("/repo", ["one", "two"]);
  asked[0]!.refuse("cannot be read");
  await settled();
  asked[1]!.answer(["b.ts"]);
  await settled();
  assert.equal(lists.entries.get("one")?.failure?.error.message, "cannot be read");
  assert.equal(lists.entries.get("one")?.files, undefined);
  assert.equal(lists.entries.get("two")?.files?.length, 1);
});
