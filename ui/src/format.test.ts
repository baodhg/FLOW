import assert from "node:assert/strict";
import { test } from "node:test";
import { joined, memorySize, percent, transferRate } from "./format.ts";

test("bộ nhớ đổi sang GB từ 1024 MB và dùng dấu phẩy", () => {
  assert.equal(joined(memorySize(890 * 1024 ** 2)), "890 MB");
  assert.equal(joined(memorySize(1023.7 * 1024 ** 2)), "1,0 GB");
  assert.equal(joined(memorySize(9241 * 1024 ** 2)), "9,0 GB");
});

test("tốc độ mạng tính theo 1000 byte", () => {
  assert.equal(joined(transferRate(0)), "0 KB/s");
  assert.equal(joined(transferRate(999_600)), "1,0 MB/s");
  assert.equal(joined(transferRate(32_235_887)), "32 MB/s");
});

test("phần trăm viết liền số", () => {
  assert.equal(joined(percent(62.84, 1)), "62,8%");
});
