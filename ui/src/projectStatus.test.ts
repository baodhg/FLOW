import assert from "node:assert/strict";
import { test } from "node:test";
import { accessText, harnessText } from "./projectStatus.ts";
import type { FlowAccess } from "./mcpServers.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const repo = (level: FlowAccess["level"], root = "/a", problem?: string): FlowAccess => ({ root, level, worktrees: "inactive", ...(problem && { problem }) });
const text = (...access: FlowAccess[]) => accessText({ access, unread_repos: [] });

test("mỗi mức quyền MCP có tên và câu riêng", () => {
  const shown = (["none", "local", "standard", "extended"] as const).map((level) => text(repo(level)));
  assert.deepEqual(shown.map(({ value }) => value), ["Chưa cấp", "Local Only", "Tiêu chuẩn", "Mở rộng"]);
  assert.equal(new Set(shown.map(({ detail }) => detail)).size, 4);
  assert.match(shown[0]!.title, /Chưa agent nào đọc được repo này qua FLOW MCP/);
});

test("không đọc được quyền thì nêu nguyên nhân và không nói repo là chưa chia sẻ", () => {
  const shown = text(repo("none"), repo("unreadable", "/b", "invalid MCP permission file"));
  assert.equal(shown.level, "unreadable");
  assert.equal(shown.title, "Chưa đọc được quyền MCP");
  assert.deepEqual(shown.rows[1], ["/b", "Không đọc được: invalid MCP permission file"]);
  assert.doesNotMatch(shown.title + shown.detail, /Chưa agent nào/);
  const unread = accessText({ access: [repo("none")], unread_repos: [{ path: "/c", reason: "dubious ownership" }] });
  assert.equal(unread.level, "unreadable");
  assert.deepEqual(unread.rows[1], ["/c", "Không đọc được: dubious ownership"]);
});

test("nhiều repo thì thanh trạng thái hiện mức rộng nhất và liệt kê từng repo", () => {
  const shown = text(repo("none"), repo("extended", "/b"), repo("standard", "/c"));
  assert.equal(shown.value, "Mở rộng");
  assert.equal(shown.title, "Quyền FLOW MCP theo từng repo");
  assert.deepEqual(shown.rows, [["/a", "Chưa cấp"], ["/b", "Mở rộng"], ["/c", "Tiêu chuẩn"]]);
  assert.equal(text().level, "none");
});

test("chưa cài, chưa khởi tạo, sai phiên bản và lỗi là bốn câu khác nhau có lý do", () => {
  const shown = [
    harnessText({ state: "missing" }),
    harnessText({ state: "not_initialised", version: "1.7.1" }),
    harnessText({ state: "unsupported", version: "9.0.0" }),
    harnessText({ state: "failed", reason: "rules are broken" }),
  ];
  assert.equal(new Set(shown.map(({ value }) => value)).size, 4);
  assert.match(shown[0]!.detail, /PATH/);
  assert.match(shown[1]!.detail, /1\.7\.1/);
  assert.match(shown[2]!.detail, /9\.0\.0/);
  assert.equal(shown[3]!.detail, "rules are broken");
  assert.deepEqual(harnessText({ state: "ready", version: "1.7.1", rules: 12 }), { value: "1.7.1", title: "Đang dùng luật của dự án", detail: "12 luật cho repo này" });
});
