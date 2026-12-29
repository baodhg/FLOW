import assert from "node:assert/strict";
import { test } from "node:test";
import { changedRows } from "./folderChanges.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const sessions = [
  { id: 1, name: "claude" },
  { id: 2, name: "codex" },
];

test("tệp mới sửa đứng trước, kèm tên agent đang chạy lúc tệp đổi", () => {
  const rows = changedRows(
    [
      { path: "a.md", status: "added", changed_at: 100, sessions: [1] },
      { path: "b.csv", status: "modified", changed_at: 300, sessions: [1, 2] },
    ],
    sessions,
  );
  assert.deepEqual(
    rows.map(({ path, agents }) => [path, agents]),
    [
      ["b.csv", ["claude", "codex"]],
      ["a.md", ["claude"]],
    ],
  );
});

test("agent đã bị xoá khỏi danh sách vẫn được đếm, không bỏ lặng lẽ", () => {
  const [row] = changedRows([{ path: "a.md", status: "added", changed_at: 1, sessions: [9] }], sessions);
  assert.deepEqual(row!.agents, ["phiên #9"]);
});
