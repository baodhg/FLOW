import assert from "node:assert/strict";
import { test } from "node:test";
import type { AgentSession } from "./core.ts";
import { sourceForSession } from "./agentHookState.ts";

const base: AgentSession = { id: 1, name: "claude", provider: "Anthropic", family: "claude", branch: "main", worktree: ".", owns_worktree: false, state: "waiting", exit_code: null, running_seconds: 1, error: null };

test("giữ nguồn, lý do và câu hỏi hook từ IPC", () => {
  assert.deepEqual(sourceForSession({ ...base, source: "hook", source_reason: null, question: "Cho phép lệnh?" }), { source: "hook", source_reason: null, question: "Cho phép lệnh?" });
});

test("nêu lý do khi trạng thái được đoán", () => {
  assert.deepEqual(sourceForSession(base), { source: "guess", source_reason: "Chưa cài hook, trạng thái được đoán theo terminal", question: null });
});

test("agent chưa mở vì đang chờ setup thì trạng thái không phải là đoán", () => {
  const waiting = { state: "setup", has_started: false, source: "guess", source_reason: "no_hook" } as Parameters<typeof sourceForSession>[0];
  assert.deepEqual(sourceForSession(waiting), { source: undefined, source_reason: null, question: null });
});
