import test from "node:test";
import assert from "node:assert/strict";
import { scheduleUpdateChecks } from "./updates.ts";

test("kiểm ngay khi mở, lặp sau 24 giờ và ngừng khi tắt", (t) => {
  t.mock.timers.enable({ apis: ["setInterval"] });
  let calls = 0;
  const stop = scheduleUpdateChecks(() => calls++);
  assert.equal(calls, 1);
  t.mock.timers.tick(86_399_999);
  assert.equal(calls, 1);
  t.mock.timers.tick(1);
  assert.equal(calls, 2);
  stop();
  t.mock.timers.tick(86_400_000);
  assert.equal(calls, 2);
});
