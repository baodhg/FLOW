import assert from "node:assert/strict";
import { test } from "node:test";
import { shareWatch } from "./changeWatch.ts";

test("nhiều khung cùng cây dùng chung một lượt theo dõi và chỉ báo khi mã đổi", () => {
  const told: string[] = [];
  const receive = new Map<string, (revision: string) => void>();
  let stopped = 0;
  const watch = shareWatch((worktree, send) => { receive.set(worktree, send); return () => { stopped += 1; receive.delete(worktree); }; });
  const leavePanel = watch("a", () => told.push("bảng"));
  const leaveDialog = watch("a", () => told.push("hộp"));
  const leaveOther = watch("b", () => told.push("cây khác"));
  assert.equal(receive.size, 2);
  receive.get("a")!("1");
  receive.get("a")!("1");
  assert.deepEqual(told, []);
  receive.get("a")!("2");
  assert.deepEqual(told, ["bảng", "hộp"]);
  leaveDialog();
  receive.get("a")!("3");
  assert.deepEqual(told, ["bảng", "hộp", "bảng"]);
  assert.equal(stopped, 0);
  leavePanel();
  leaveOther();
  assert.equal(stopped, 2);
  watch("a", () => told.push("mở lại"));
  receive.get("a")!("4");
  assert.equal(told.length, 3);
});
