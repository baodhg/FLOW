import assert from "node:assert/strict";
import { test } from "node:test";
import { hasLog, lastError, logText } from "./checkLog.ts";
import type { Check, CheckLog, LogLine } from "./core.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const line = (kind: LogLine["kind"], text: string, omitted = 0): LogLine => ({ kind, text, omitted });
const log: CheckLog = { lines: [line("group", "Run test"), line("error", "một"), line("redacted", ""), line("text", "dài", 1200), line("error", "hai"), line("text", "dọn")], omitted_before: 3, omitted_after: 1 };

test("chép log nêu số dòng bỏ, dòng bị che và số ký tự bị cắt", () => {
  assert.equal(logText(log), "Còn 3 dòng phía trước không hiện\nRun test\nmột\n[đã che]\ndài … còn 1.200 ký tự\nhai\ndọn\nCòn 1 dòng phía sau không hiện");
  assert.equal(logText({ lines: [line("text", "a")], omitted_before: 0, omitted_after: 0 }), "a");
});

test("mở log ở lỗi cuối cùng, không có lỗi thì không chọn dòng nào", () => {
  assert.equal(lastError(log), 4);
  assert.equal(lastError({ ...log, lines: [line("text", "a")] }), -1);
});

test("chỉ job đã chạy xong bước nào đó mới có log", () => {
  const step = { name: "a", state: "failed" as const, started_at: null, completed_at: null };
  const check: Check = { name: "a", workflow: null, state: "failed", started_at: null, completed_at: null, page: "https://github.com/a/b/actions/runs/1/job/2", steps: [step], steps_omitted: 0 };
  assert.equal(hasLog(check), true);
  assert.equal(hasLog({ ...check, state: "passed" }), true);
  assert.equal(hasLog({ ...check, state: "running" }), false);
  assert.equal(hasLog({ ...check, steps: [] }), false);
  assert.equal(hasLog({ ...check, page: null }), false);
});
