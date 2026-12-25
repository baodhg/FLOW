import assert from "node:assert/strict";
import { test } from "node:test";
import type { AgentSession, ConfiguredAgent, PastSession, PastSessionPage } from "./core.ts";
import { groupByDay, markParts, resumeBlock, runningCopy, skippedTotals, withEarlier } from "./pastSessions.ts";

const NOW = new Date(2026, 11, 25, 9, 30).getTime();
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const past = (id: string, last_active_at: number, change: Partial<PastSession> = {}): PastSession => ({ id, agent: "claude", provider: "Anthropic", title: id, folder: "/a", folder_exists: true, worktree: "/a", branch: "main", last_active_at, turns: 3, excerpt: null, ...change });
const agent = (change: Partial<ConfiguredAgent> = {}) => ({ name: "claude", enabled: true, program_found: true, ...change }) as ConfiguredAgent;

test("nhóm phiên theo ngày trên lịch, mới nhất trước, bỏ nhóm rỗng", () => {
  const groups = groupByDay([past("cũ", at(20, 8)), past("khuya hôm qua", at(24, 23, 59)), past("sớm nay", at(25, 0, 1)), past("vừa xong", at(25, 9))], NOW);
  assert.deepEqual(groups.map(({ title, sessions }) => [title, sessions.map(({ id }) => id)]), [
    ["Hôm nay", ["vừa xong", "sớm nay"]],
    ["Hôm qua", ["khuya hôm qua"]],
    ["Trước đó", ["cũ"]],
  ]);
  assert.deepEqual(groupByDay([past("cũ", at(1, 8))], NOW).map(({ title }) => title), ["Trước đó"]);
});

test("không tiếp tục được thì nêu lý do, thư mục mất đứng trước", () => {
  assert.equal(resumeBlock(past("x", NOW), [agent()]), undefined);
  assert.equal(resumeBlock(past("x", NOW, { folder_exists: false }), [agent({ enabled: false })]), "Thư mục không còn");
  assert.equal(resumeBlock(past("x", NOW, { worktree: null }), [agent()]), "Không nằm trong worktree git");
  assert.equal(resumeBlock(past("x", NOW), [agent({ enabled: false })]), "claude đang tắt");
  assert.equal(resumeBlock(past("x", NOW), [agent({ program_found: false })]), "Không tìm thấy claude");
  assert.equal(resumeBlock(past("x", NOW), []), "Không tìm thấy claude");
  assert.equal(resumeBlock(past("x", NOW), undefined), "Chưa đọc được agent");
});

test("phiên đã tiếp tục và còn chạy thì tìm ra để không chạy hai lần", () => {
  const session = (id: number, state: AgentSession["state"], resumed_from?: string) => ({ id, state, resumed_from }) as AgentSession;
  assert.equal(runningCopy("x", [session(1, "exited", "x"), session(2, "waiting", "x"), session(3, "running")])?.id, 2);
  assert.equal(runningCopy("x", [session(1, "exited", "x")]), undefined);
});

test("tệp bị bỏ qua được đếm theo từng lý do", () => {
  const totals = skippedTotals([
    { path: "a", reason: "damaged", detail: "" },
    { path: "b", reason: "too_large", detail: "" },
    { path: "c", reason: "damaged", detail: "" },
    { path: "d", reason: "unknown_format", detail: "" },
  ]);
  assert.deepEqual(totals, [{ label: "Tệp hỏng", total: 2 }, { label: "Quá lớn", total: 1 }, { label: "Định dạng lạ", total: 1 }]);
  assert.deepEqual(skippedTotals([]), []);
});

test("tô chỗ khớp không phân biệt dấu và hoa thường, giữ nguyên chữ gốc", () => {
  assert.deepEqual(markParts("Sửa Đường dẫn", "duong"), [{ text: "Sửa ", isMatch: false }, { text: "Đường", isMatch: true }, { text: " dẫn", isMatch: false }]);
  assert.deepEqual(markParts("abc", "  "), [{ text: "abc", isMatch: false }]);
  assert.equal(markParts("a.b a.b", "a.b").filter(({ isMatch }) => isMatch).length, 2);
});

test("trang trước ghép lên đầu và cập nhật số lượt còn lại", () => {
  const page = (texts: string[], earlier_turns: number) => ({ turns: texts.map((text) => ({ text })), earlier_turns, redacted_lines: 2 }) as PastSessionPage;
  const joined = withEarlier(page(["c", "d"], 2), page(["a", "b"], 0));
  assert.deepEqual(joined.turns.map(({ text }) => text), ["a", "b", "c", "d"]);
  assert.deepEqual([joined.earlier_turns, joined.redacted_lines], [0, 2]);
});
