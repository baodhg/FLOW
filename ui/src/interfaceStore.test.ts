import assert from "node:assert/strict";
import { test } from "node:test";
import { InterfaceStore } from "./interfaceStore.ts";

const isNumber = (value: unknown): value is number => typeof value === "number";
const settled = () => new Promise((resolve) => setTimeout(resolve, 5));

function bench(read: () => Promise<Record<string, unknown>>, save?: (name: string, value: unknown) => Promise<unknown>) {
  const saved: [string, unknown][] = [];
  const store = new InterfaceStore({ read, save: save ?? (async (name, value) => void saved.push([name, value])), pauseMs: 0 });
  return { store, saved };
}

test("đọc giá trị đã lưu, giá trị không dùng được thì lấy mặc định", async () => {
  const { store } = bench(async () => ({ width: 240, height: "tall" }));
  await store.load();
  assert.equal(store.value("width", 200, isNumber), 240);
  assert.equal(store.value("height", 100, isNumber), 100);
});

test("đổi nhiều lần liền nhau thì chỉ ghi giá trị cuối, về mặc định thì xoá", async () => {
  const { store, saved } = bench(async () => ({ width: 240 }));
  await store.load();
  store.change("width", 250, 200);
  store.change("width", 260, 200);
  assert.equal(store.value("width", 200, isNumber), 260);
  await settled();
  assert.deepEqual(saved, [["width", 260]]);
  store.change("width", 200, 200);
  await settled();
  assert.deepEqual(saved.at(-1), ["width", null]);
});

test("không đọc được tệp cài đặt thì nêu lỗi và không ghi gì", async () => {
  const { store, saved } = bench(async () => Promise.reject(new Error("line 3 column 1")));
  await store.load();
  assert.match(String(store.failure), /line 3 column 1/);
  store.change("width", 250, 200);
  await settled();
  assert.equal(store.value("width", 200, isNumber), 250);
  assert.deepEqual(saved, []);
});

test("ghi hỏng thì nêu lỗi, ghi được thì hết lỗi", async () => {
  let isFull = true;
  const { store } = bench(
    async () => ({}),
    async () => {
      if (isFull) throw new Error("disk full");
    },
  );
  await store.load();
  store.change("width", 250, 200);
  await settled();
  assert.match(String(store.failure), /disk full/);
  isFull = false;
  store.change("width", 260, 200);
  await settled();
  assert.equal(store.failure, undefined);
});
