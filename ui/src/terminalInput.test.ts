import assert from "node:assert/strict";
import { test } from "node:test";
import { orderedInput } from "./terminalInput.ts";

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test("phím gõ trong lúc đang gửi được gộp lại và giữ đúng thứ tự", async () => {
  const sent: string[] = [];
  const release: (() => void)[] = [];
  const input = orderedInput((text) => {
    sent.push(text);
    return new Promise<void>((resolve) => release.push(resolve));
  }, assert.fail);
  for (const key of "abc") input(key);
  assert.deepEqual(sent, ["a"]);
  release[0]!();
  await settle();
  assert.deepEqual(sent, ["a", "bc"]);
});

test("gửi hỏng thì báo lỗi một lần và nhận phím tiếp theo", async () => {
  const failures: unknown[] = [];
  let isBroken = true;
  const sent: string[] = [];
  const input = orderedInput(async (text) => {
    if (isBroken) throw new Error("closed");
    sent.push(text);
  }, (reason) => failures.push(reason));
  input("a");
  await settle();
  isBroken = false;
  input("b");
  await settle();
  assert.equal(failures.length, 1);
  assert.deepEqual(sent, ["b"]);
});
