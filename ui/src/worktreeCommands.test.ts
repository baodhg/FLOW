import assert from "node:assert/strict";
import { test } from "node:test";
import type { AgentSession } from "./core.ts";
import { commandPlaces, commandText, commandsOf, isSameSession } from "./worktreeCommands.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const session = (change: Partial<AgentSession> = {}): AgentSession => ({ id: 1, name: "claude", provider: "Example", family: null, branch: "main", worktree: "/a", owns_worktree: true, state: "setup", exit_code: null, running_seconds: 0, error: null, has_started: false, setup: null, archive: null, agent_session_id: null, resumed_from: null, resumed_title: null, ...change });
const running = { terminal: 7, state: "running", exit_code: null } as const;

test("lệnh của phiên theo thứ tự setup rồi archive, không có thì rỗng", () => {
  assert.deepEqual(commandsOf(session()), []);
  assert.deepEqual(commandsOf(session({ archive: { ...running, terminal: 9 }, setup: running })).map(({ kind, terminal }) => [kind, terminal]), [["setup", 7], ["archive", 9]]);
});

test("trạng thái lệnh nêu mã thoát khi lỗi và phân biệt dừng với quá hạn", () => {
  assert.equal(commandText({ ...running, state: "failed", exit_code: 7 }), "lỗi, mã thoát 7");
  assert.equal(commandText({ ...running, state: "failed" }), "lỗi, không có mã thoát");
  assert.equal(commandText({ ...running, state: "stopped" }), "đã dừng");
  assert.equal(commandText({ ...running, state: "timed_out" }), "quá thời hạn");
});

test("mỗi terminal lệnh gắn với cây của phiên", () => {
  assert.deepEqual([...commandPlaces([session({ setup: running }), session({ id: 2 })], ({ worktree }) => [worktree])], [[7, ["/a"]]]);
});

test("danh sách phiên không đổi khi chỉ số giây tăng, có đổi khi trạng thái setup đổi", () => {
  const before = session({ setup: running });
  assert.equal(isSameSession(before, session({ setup: { ...running }, running_seconds: 9 })), true);
  assert.equal(isSameSession(before, session({ setup: { ...running, state: "done", exit_code: 0 } })), false);
});

test("bỏ qua hai đồng hồ sức khỏe nhưng nhận ra đổi trạng thái hoặc mất dữ liệu", () => {
  const health = { status: "quiet" as const, quiet_seconds: 2, hook_age_seconds: 1 };
  const before = session({ health });
  assert.equal(isSameSession(before, session({ health: { ...health, quiet_seconds: 3, hook_age_seconds: 2 } })), true);
  assert.equal(isSameSession(before, session({ health: { ...health, status: "active" } })), false);
  assert.equal(isSameSession(before, session()), false);
  assert.equal(isSameSession(session(), before), false);
});

test("phiên nhận chẩn đoán mới và xóa mẫu cũ dù trạng thái hook giữ nguyên", () => {
  const health = { status: "working", quiet_seconds: 8, hook_age_seconds: 9, sample_count: 0, stall_after_seconds: 120 } as const;
  const runtime = { activity: "busy_without_progress", sustained_cpu: true, sustained_memory: false } as const;
  const before = session({ health: { ...health, runtime } });
  assert.equal(isSameSession(before, session({ health: { ...health, quiet_seconds: 10, runtime } })), true);
  assert.equal(isSameSession(before, session({ health: { ...health, runtime: { ...runtime, activity: "computing" } } })), false);
  assert.equal(isSameSession(before, session({ health: { ...health, runtime: { ...runtime, sustained_memory: true } } })), false);
  assert.equal(isSameSession(before, session({ health })), false);
});
