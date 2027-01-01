import assert from "node:assert/strict";
import { test } from "node:test";
import { diskSize, fileSize, joined, memorySize, percent, sessionNumber, transferRate, shortAge } from "./format.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

test("bộ nhớ đổi sang GB từ 1000 MB để dấu chấm hàng nghìn không bị đọc thành phần thập phân", () => {
  assert.equal(joined(memorySize(890 * 1024 ** 2)), "890 MB");
  assert.equal(joined(memorySize(999 * 1024 ** 2)), "999 MB");
  assert.equal(joined(memorySize(1009 * 1024 ** 2)), "1,0 GB");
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

test("tuổi ngắn theo kiểu Orca: vừa, phút, giờ, ngày", () => {
  const now = 10 * 86_400_000;
  assert.equal(shortAge(now - 59_000, now), "vừa");
  assert.equal(shortAge(now - 3 * 60_000, now), "3m");
  assert.equal(shortAge(now - 59 * 60_000, now), "59m");
  assert.equal(shortAge(now - 2 * 3_600_000, now), "2h");
  assert.equal(shortAge(now - 23 * 3_600_000 - 59 * 60_000, now), "23h");
  assert.equal(shortAge(now - 3 * 86_400_000, now), "3d");
  assert.equal(shortAge(now + 5_000, now), "vừa");
});

test("dung lượng ổ đĩa đổi sang TB từ 1000 GB", () => {
  assert.equal(joined(diskSize(994_662_584_320)), "995 GB");
  assert.equal(joined(diskSize(1_995_000_000_000)), "2,00 TB");
});

test("cỡ tệp đổi đơn vị đúng ở ranh giới", () => {
  assert.deepEqual([0, 999, 1000, 999_499, 999_500, 8_388_608].map((bytes) => joined(fileSize(bytes))), ["0 B", "999 B", "1 KB", "999 KB", "1,0 MB", "8,4 MB"]);
});

test("số phiên ngắn, giữ đủ bốn chữ số và phân biệt hai phiên mở liền nhau", () => {
  assert.deepEqual([1_798_548_419_574_648, 1_798_548_419_574_650, 1_798_548_419_570_007, 12].map(sessionNumber), ["#4648", "#4650", "#0007", "#12"]);
});
