import assert from "node:assert/strict";
import { test } from "node:test";
import { CHART_WIDTH, areaPaths, slotAt, xOf } from "./trend.ts";

const same = (value: number) => value;

test("chỗ thiếu số đo để trống, không nối thành đường", () => {
  const zero = [0, 0, 0, 0, 0];
  assert.equal(areaPaths(zero, [1, 2, null, 3, 4], same, 5).length, 2);
  assert.equal(areaPaths(zero, [1, 2, 3, 4, 5], same, 5).length, 1);
  assert.equal(areaPaths([0, 0], [null, null], same, 5).length, 0);
});

test("mẫu mới nhất luôn nằm ở mép phải", () => {
  assert.equal(xOf(1, 2, 60), CHART_WIDTH);
  assert.equal(xOf(59, 60, 60), CHART_WIDTH);
});

test("rê chuột vào phần chưa có mẫu thì không chọn mẫu nào", () => {
  assert.equal(slotAt(0, 10, 60), null);
  assert.equal(slotAt(1, 10, 60), 9);
  assert.equal(slotAt(0, 60, 60), 0);
});
