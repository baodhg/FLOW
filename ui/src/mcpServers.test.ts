import assert from "node:assert/strict";
import { test } from "node:test";
import { flowCommand, destinationText, stateIcon, stateText } from "./mcpServers.ts";
import type { McpCheck, McpState } from "./mcpServers.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const check = (state: McpState, reason: string | null = null): McpCheck => ({ state, reason, checked_at_ms: 7 });
const age = (at: number) => `lúc ${at}`;

test("server chạy được thì không có ký hiệu, chưa kiểm thì vẫn có", () => {
  assert.equal(stateIcon(check("ready")), null);
  assert.equal(stateIcon(null), "idle");
  assert.equal(stateText(null, age), "Chưa kiểm");
});

test("cần đăng nhập là chấm chờ, các lỗi khác là dấu hỏng", () => {
  assert.equal(stateIcon(check("needs_sign_in")), "attention");
  for (const state of ["command_missing", "unreachable", "failed"] as const) assert.equal(stateIcon(check(state)), "failed");
});

test("chú giải trạng thái có lý do và lần kiểm gần nhất", () => {
  assert.equal(stateText(check("command_missing", "uvx: not found in PATH"), age), "Không tìm thấy lệnh\nuvx: not found in PATH\nLần kiểm: lúc 7");
  assert.equal(stateText(check("ready"), age), "Chạy được\nLần kiểm: lúc 7");
});

test("nơi gửi nêu đủ host ngoài máy", () => {
  assert.equal(destinationText({ kind: "outside", hosts: ["a.example", "b.example"] }), "Gửi dữ liệu tới a.example, b.example");
  assert.equal(destinationText({ kind: "local" }), "Trên máy này");
  assert.equal(destinationText({ kind: "unknown" }), "Chưa rõ nơi gửi");
});

test("lệnh MCP giữ mức mở rộng và bảo vệ đường dẫn có dấu nháy hoặc lệnh shell", () => {
  assert.equal(flowCommand({ root: "/a b/o'k/$(pwd)", level: "extended", worktrees: "confirm" }), "flow-local mcp-access extended --repo '/a b/o'\\''k/$(pwd)' --desk-worktrees");
  assert.equal(flowCommand({ root: "/repo", level: "none", worktrees: "inactive" }), "flow-local mcp-access standard --repo '/repo' --desk-worktrees");
});

test("không gợi ý ghi đè khi lỗi quyền hoặc lệnh có ký tự điều khiển", () => {
  assert.equal(flowCommand({ root: "/repo", level: "unreadable", worktrees: "unknown" }), null);
  assert.equal(flowCommand({ root: "/repo\nabc", level: "standard", worktrees: "confirm" }), null);
});

test("cấp lại giữ đường dẫn Harness và không gợi ý lệnh khi đã bật", () => {
  const repo = { root: "/repo", level: "standard", harness: "/My Apps/flow" } as const;
  assert.equal(flowCommand({ ...repo, worktrees: "confirm" }), "flow-local mcp-access standard --repo '/repo' --desk-worktrees --harness '/My Apps/flow'");
  assert.equal(flowCommand({ ...repo, worktrees: "enabled" }), null);
});
