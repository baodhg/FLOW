import assert from "node:assert/strict";
import { test } from "node:test";
import { agentName, takenBranch, agentNote, isCloudProvider, pastedText, providerLabel, runningTime } from "./agentText.ts";

test("thời gian chạy gọn và luôn thấy hai đơn vị lớn nhất", () => {
  assert.equal(runningTime(8), "0:08");
  assert.equal(runningTime(754), "12:34");
  assert.equal(runningTime(3_725), "1:02:05");
});

test("nhãn nhà cung cấp nói rõ mã đi đâu", () => {
  assert.equal(providerLabel("Anthropic"), "Gửi mã tới Anthropic");
  assert.equal(providerLabel("local"), "Chạy tại máy");
  assert.equal(providerLabel(" Tại máy "), "Chạy tại máy");
});

test("nhà cung cấp ngoài máy là đám mây, tại máy là cục bộ", () => {
  assert.equal(isCloudProvider("OpenAI"), true);
  assert.equal(isCloudProvider("local"), false);
  assert.equal(isCloudProvider(" Tại máy "), false);
});

test("tên gợi ý chưa trùng nhánh hay thư mục nào", () => {
  assert.equal(agentName("claude", []), "claude-1");
  assert.equal(agentName("claude", ["agent/claude-1", "main", "/w/claude-2"]), "claude-3");
  assert.equal(agentName("Claude Code!", []), "Claude-Code-1");
});

test("chữ gửi cho agent nằm trọn trong một lần dán, không mang phím điều khiển", () => {
  assert.equal(pastedText("a\nb\tc"), "\x1b[200~a\nb\tc\x1b[201~");
  assert.equal(pastedText("a\x1b[201~\rrm -rf\x03\x7f\u009bx"), "\x1b[200~a[201~\nrm -rfx\x1b[201~");
  assert.equal(pastedText("a\r\nb"), "\x1b[200~a\nb\x1b[201~");
});

test("chỉ agent không tìm thấy chương trình mới có dòng chữ, còn lại là ký hiệu nhà cung cấp", () => {
  assert.equal(agentNote({ program_found: true }), undefined);
  assert.equal(agentNote({ program_found: false }), "Không tìm thấy chương trình trong PATH");
});

test("lỗi trùng nhánh cho biết tên nhánh để gợi ý tên kế tiếp", () => {
  assert.equal(takenBranch("branch agent/claude-1 already exists"), "agent/claude-1");
  assert.equal(takenBranch("cannot create worktree"), undefined);
  assert.equal(agentName("claude", [takenBranch("branch agent/claude-1 already exists")!]), "claude-2");
});
