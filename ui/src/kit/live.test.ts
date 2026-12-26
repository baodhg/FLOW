import assert from "node:assert/strict";
import { test } from "node:test";
import { LIVE_WIDTH, liveShapes, liveX, nearestAge, slideOf } from "./live.ts";

const same = (value: number) => value;
const zero = [0, 0, 0, 0, 0];

test("mất mẫu hoặc máy ngủ thì đường bị ngắt, không nối qua", () => {
  assert.equal(liveShapes([8, 6, 4, 2, 0], zero, [1, 2, 3, 4, 5], same, 120, 2).length, 1);
  assert.equal(liveShapes([8, 6, 4, 2, 0], zero, [1, 2, null, 4, 5], same, 120, 2).length, 2);
  assert.equal(liveShapes([608, 606, 4, 2, 0], zero, [1, 2, 3, 4, 5], same, 3600, 2).length, 2);
});

test("chỉ số đo cách lượt vẫn là một đường liền", () => {
  assert.equal(liveShapes([8, 6, 4, 2, 0], zero, [1, null, 3, null, 5], same, 120, 4).length, 1);
});

test("mẫu mới nhất nằm ở mép phải, mẫu cũ nhất ở mép trái", () => {
  assert.equal(liveX(0, 120), LIVE_WIDTH);
  assert.equal(liveX(120, 120), 0);
});

test("rê vào chỗ chưa có mẫu thì không chọn mẫu nào", () => {
  assert.equal(nearestAge([4, 2, 0], 1, 120, 2), 2);
  assert.equal(nearestAge([4, 2, 0], 0.5, 120, 2), null);
  assert.equal(nearestAge([], 1, 120, 2), null);
});

test("biểu đồ trượt đúng bằng thời gian vừa trôi qua", () => {
  assert.deepEqual(slideOf(1000, 3000, 120), { percent: 100 / 60, seconds: 2 });
  assert.equal(slideOf(undefined, 3000, 120), undefined);
  assert.equal(slideOf(3000, 3000, 120), undefined);
  assert.equal(slideOf(0, 60_000, 120), undefined);
});
