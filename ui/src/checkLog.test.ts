import assert from "node:assert/strict";
import { test } from "node:test";
import { requestPreview } from "./agentWorkflow.ts";
import { hasLog, lastError, logContext, logText } from "./checkLog.ts";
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

const step = { name: "a", state: "failed" as const, started_at: null, completed_at: null };
const check: Check = { name: "ui", workflow: "Check", state: "failed", started_at: null, completed_at: null, page: "https://github.com/a/b/actions/runs/1/job/2", steps: [step], steps_omitted: 0 };

test("giao log cho agent thì lấy 80 dòng tới hết lỗi cuối, đúng số dòng gốc và đếm mọi dòng không gửi", () => {
  const lines = [...Array.from({ length: 100 }, (_, index) => line("text", `dòng ${index}`)), line("error", "hỏng"), line("text", "dọn"), line("text", "xong")];
  const context = logContext("/cây", check, "0123456789abcdef", { lines, omitted_before: 318, omitted_after: 4 });
  assert.equal(context.label, "CI log Check / ui @ 0123456");
  assert.equal(context.lines.length, 80);
  assert.equal(context.lines.at(-1), "hỏng");
  assert.equal(context.first, 318 + 21 + 1);
  assert.equal(context.omitted, 318 + 21 + 2 + 4);
  const sent = requestPreview("sửa", [context], "/cây");
  assert.match(sent, /\n340: dòng 21\n/);
  assert.match(sent, /\n419: hỏng\n/);
  assert.match(sent, /0 redacted lines excluded; 345 omitted lines\./);
});

test("giao log bỏ và đếm dòng bị che, nêu số ký tự bị cắt, không có lỗi thì lấy đoạn cuối", () => {
  const context = logContext("/cây", { ...check, workflow: null }, "0123456789abcdef", log);
  assert.equal(context.label, "CI log ui @ 0123456");
  assert.deepEqual(context.lines, ["Run test", "một", "[redacted]", "dài … 1200 more characters", "hai"]);
  assert.match(requestPreview("sửa", [context], "/cây"), /1 redacted lines excluded; 5 omitted lines\./);
  const plain = logContext("/cây", check, "0123456789abcdef", { lines: Array.from({ length: 90 }, (_, index) => line("text", String(index))), omitted_before: 0, omitted_after: 0 });
  assert.equal(plain.lines[0], "10");
  assert.equal(plain.lines.at(-1), "89");
});

test("chỉ job đã chạy xong bước nào đó mới có log", () => {
  assert.equal(hasLog(check), true);
  assert.equal(hasLog({ ...check, state: "passed" }), true);
  assert.equal(hasLog({ ...check, state: "running" }), false);
  assert.equal(hasLog({ ...check, steps: [] }), false);
  assert.equal(hasLog({ ...check, page: null }), false);
});
