import assert from "node:assert/strict";
import { test } from "node:test";
import { citationLine, askActivity, askScope, updateAsk, applyEvent, elapsed, projectFacts, toSteps } from "./ask.ts";
import type { AskEntry, AskEvent, AskReport } from "./ask.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const started: AskEntry = { id: "1", question: "?", worktree: ".", place: "main", startedAt: 1000, steps: [], state: "running" };
const read: AskEvent = { kind: "step", step: { tool: "read", target: "src/deep/loan.rs:3-9" } };
const check: AskEvent = { kind: "step", step: { tool: "check", target: "" } };
const complete = (status: AskReport["status"]) => ({ kind: "complete", answer: { data: { status } }, project: { rules: 2, plans: 0, memory: 5 } }) as AskEvent;

test("chỉ đánh dấu khi nguyên văn cả khoảng trích dẫn còn đúng tại vị trí cũ", () => {
  const citation = { path: "a", start_line: 2, end_line: 3, quote: " a\nb" };
  assert.equal(citationLine(citation, ["", "\ta", "b", "new"]), 2);
  assert.equal(citationLine(citation, ["", " a", "changed"]), undefined);
  assert.equal(citationLine(citation, ["", " a"]), undefined);
  assert.equal(citationLine(citation, [" a", "b"]), undefined);
  assert.equal(citationLine({ ...citation, start_line: 0 }, []), undefined);
});

test("mỗi bước xong có thời gian riêng và chỉ bước cuối đang chạy", () => {
  const entry = applyEvent(applyEvent(started, read, 4000), check, 9000);
  assert.deepEqual(
    toSteps(entry).map(({ label, target, detail, state }) => [label, target, detail, state]),
    [
      ["Đọc", "loan.rs:3-9", "8s", "done"],
      ["Đối chiếu trích dẫn", "", undefined, "current"],
    ],
  );
  assert.equal(toSteps(entry)[0]!.targetTip, "src/deep/loan.rs:3-9");
});

test("chưa có bước nào thì hiện đang đọc repo", () => {
  assert.deepEqual(toSteps(started), [{ id: "0", label: "Đọc repo", state: "current" }]);
});

test("câu trả lời, thiếu bằng chứng và dừng là ba kết quả khác nhau", () => {
  const running = applyEvent(started, read, 2000);
  assert.equal(applyEvent(running, complete("answered"), 3000).state, "answered");
  assert.equal(applyEvent(running, complete("insufficient"), 3000).state, "insufficient");
  const stopped = applyEvent(running, { kind: "cancelled" }, 3000);
  assert.equal(stopped.endedAt, 3000);
  assert.equal(toSteps(stopped).at(-1)!.state, "waiting");
});

test("sự kiện đến sau khi đã dừng không đổi kết quả", () => {
  const stopped = applyEvent(started, { kind: "cancelled" }, 3000);
  assert.equal(applyEvent(stopped, read, 4000), stopped);
});

test("thời gian dài hơn một phút hiện cả phút và giây", () => {
  assert.equal(elapsed(0, 59_000), "59s");
  assert.equal(elapsed(0, 146_000), "2m 26s");
});

test("câu trả lời giữ số luật và ghi nhớ đã đưa vào, bỏ loại không có", () => {
  const entry = applyEvent(started, complete("answered"), 3000);
  assert.deepEqual(projectFacts(entry.project), [
    ["luật dự án", 2],
    ["ghi nhớ", 5],
  ]);
  assert.deepEqual(projectFacts(undefined), []);
});

test("cùng mã cây ở hai repo không dùng chung bản nháp, bước đến muộn hay câu hỏi lại", () => {
  const a = askScope("/a", ".");
  const b = askScope("/b", ".");
  const other = askScope("/a", "other");
  let history = updateAsk(new Map(), a, () => ({ entries: [started], draft: "A" }));
  history = updateAsk(history, b, () => ({ entries: [{ ...started, id: "2" }], draft: "B" }));
  history = updateAsk(history, a, (state) => ({ ...state, entries: state.entries.map((item) => applyEvent(item, read, 3000)) }));
  assert.equal(history.get(a)?.entries[0]?.steps.length, 1);
  assert.equal(history.get(b)?.entries[0]?.steps.length, 0);
  assert.equal(history.get(b)?.draft, "B");
  assert.equal(history.get(a)?.draft, "A");
  assert.equal(history.has(other), false);
  assert.notEqual(askScope("/a/b", "c"), askScope("/a", "b/c"));
});

test("cây khác giữ nháp và không thể hỏi đè hay dừng lượt đang chạy", () => {
  const a = askScope("/a", ".");
  const b = askScope("/b", ".");
  const active = updateAsk(new Map(), a, () => ({ entries: [started], draft: "" }));
  const history = updateAsk(active, b, () => ({ entries: [], draft: "B" }));
  assert.deepEqual(askActivity(history, a), { running: started, busyElsewhere: undefined });
  assert.deepEqual(askActivity(history, b), { running: undefined, busyElsewhere: "main" });
  assert.equal(history.get(b)?.draft, "B");
  for (const state of ["answered", "failed", "cancelled", "insufficient"] as const) {
    const ended = updateAsk(history, a, () => ({ entries: [{ ...started, state }], draft: "" }));
    assert.deepEqual(askActivity(ended, b), { running: undefined, busyElsewhere: undefined });
  }
});

test("xóa nháp cuối dọn phạm vi rỗng, giữ lượt chạy và nháp cây khác", () => {
  const active = updateAsk(new Map(), "active", () => ({ entries: [started], draft: "" }));
  let history = updateAsk(active, "draft", () => ({ entries: [], draft: " " }));
  for (let i = 0; i < 1000; i++) {
    const scope = askScope("/repo", String(i));
    history = updateAsk(history, scope, (state) => ({ ...state, draft: "x" }));
    history = updateAsk(history, scope, (state) => ({ ...state, draft: "" }));
    history = updateAsk(history, scope, (state) => ({ ...state, entries: state.entries.slice() }));
  }
  assert.equal(history.size, 2);
  assert.equal(history.get("draft")?.draft, " ");
  assert.equal(history.get("active")?.entries[0], started);
  assert.equal(active.size, 1);
});
