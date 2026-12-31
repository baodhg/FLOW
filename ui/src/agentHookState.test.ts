import assert from "node:assert/strict";
import { test } from "node:test";
import type { AgentSession } from "./core.ts";
import { sourceForSession } from "./agentHookState.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const base: AgentSession = { id: 1, name: "claude", provider: "Anthropic", family: "claude", branch: "main", worktree: ".", owns_worktree: false, state: "waiting", exit_code: null, running_seconds: 1, error: null };

test("giữ nguồn, lý do và câu hỏi hook từ IPC", () => {
  assert.deepEqual(sourceForSession({ ...base, source: "hook", source_reason: null, question: "Cho phép lệnh?" }), { source: "hook", source_reason: null, question: "Cho phép lệnh?", turn_error: null });
});

test("nêu lý do khi trạng thái được đoán", () => {
  assert.equal(sourceForSession({ ...base, source: "hook", turn_error: "API Error" }).turn_error, "API Error");
  assert.equal(sourceForSession({ ...base, state: "exited", source: "hook", turn_error: "API Error" }).turn_error, null);
  assert.deepEqual(sourceForSession(base), { source: "guess", source_reason: "Chưa cài hook, trạng thái được đoán theo terminal", question: null, turn_error: null });
});

test("agent chưa mở vì đang chờ setup thì trạng thái không phải là đoán", () => {
  const waiting = { state: "setup", has_started: false, source: "guess", source_reason: "no_hook" } as Parameters<typeof sourceForSession>[0];
  assert.deepEqual(sourceForSession(waiting), { source: undefined, source_reason: null, question: null, turn_error: null });
});

test("phiên đã dừng, lỗi hoặc thoát không hiện câu hỏi cũ hay nhãn đoán", () => {
  for (const state of ["stopped", "exited", "failed"] as const) {
    for (const source of ["hook", "guess"] as const) {
      const session = { ...base, state, source, question: "Cho phép lệnh?" };
      assert.deepEqual(sourceForSession(session), { source: undefined, source_reason: null, question: null, turn_error: null });
    }
  }
});
