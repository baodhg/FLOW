import assert from "node:assert/strict";
import { test } from "node:test";
import { orderedInput, startsAgain } from "./terminalInput.ts";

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

const press = (key: string, change = {}) => ({ key, repeat: false, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...change });

test("phím bất kỳ mở lại terminal đã thoát", () => {
  for (const key of ["a", "Enter", " ", "Escape", "ArrowUp"]) assert.equal(startsAgain(press(key)), true, key);
  assert.equal(startsAgain(press("A", { shiftKey: true })), true);
});

test("phím giữ, phím bổ trợ, phím tắt và phím cuộn không mở lại terminal đã thoát", () => {
  assert.equal(startsAgain(press("d", { repeat: true })), false);
  for (const key of ["Shift", "Control", "Alt", "Meta", "CapsLock", "Fn"]) assert.equal(startsAgain(press(key)), false, key);
  assert.equal(startsAgain(press("c", { metaKey: true })), false);
  assert.equal(startsAgain(press("d", { ctrlKey: true })), false);
  assert.equal(startsAgain(press("PageUp", { shiftKey: true })), false);
});
