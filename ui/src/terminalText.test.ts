import assert from "node:assert/strict";
import { test } from "node:test";
import { byteSize, exitLine, failureLine, tabNames } from "./terminalText.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

test("tab trùng tên thì thêm số thứ tự từ tab thứ hai", () => {
  assert.deepEqual(tabNames(["zsh", "npm", "zsh", "cargo", "zsh"]), ["zsh", "npm", "zsh 2", "cargo", "zsh 3"]);
});

test("dòng báo thoát là một dòng mờ có mã thoát hoặc tín hiệu", () => {
  assert.equal(exitLine(23, null), "\x1b[0;90mTiến trình đã thoát, mã 23\x1b[0m");
  assert.equal(exitLine(1, "Killed: 9"), "\x1b[0;90mTiến trình đã dừng, tín hiệu Killed: 9\x1b[0m");
  assert.equal(exitLine(null, null), "\x1b[0;90mTiến trình đã thoát, không rõ mã\x1b[0m");
});

test("dòng báo lỗi nêu nguyên nhân và không chuyển được mã điều khiển vào terminal", () => {
  assert.equal(failureLine("cannot open a terminal", ["bad\x1b]0;x\x07\r\npath"]), "\x1b[0;31mcannot open a terminal → bad ]0;x path\x1b[0m");
});

test("cỡ đầu ra bị bỏ dùng đơn vị quen thuộc và không làm tròn về không", () => {
  assert.equal(byteSize(12), "12 B");
  assert.equal(byteSize(1536), "1,5 KB");
  assert.equal(byteSize(4 * 1024 * 1024), "4 MB");
  assert.equal(byteSize(3 * 1024 ** 3), "3 GB");
});
