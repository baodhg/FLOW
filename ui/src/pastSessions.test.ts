import assert from "node:assert/strict";
import { test } from "node:test";
import type { AgentSession, ConfiguredAgent, PastSession, PastSessionPage } from "./core.ts";
import { groupByDay, markParts, resumeBlock, runningCopy, skippedTotals, withEarlier } from "./pastSessions.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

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

const live = (state: AgentSession["state"], change: Partial<AgentSession> = {}) =>
  ({ state, name: "claude", family: "claude", worktree: "/a", agent_session_id: null, resumed_from: "x", ...change }) as AgentSession;

test("mở đúng phiên đang chạy, chờ hoặc xong lượt, bỏ qua phiên đã kết thúc", () => {
  const ended = [live("exited"), live("failed"), live("stopped")];
  assert.equal(runningCopy(past("x", NOW), ended), undefined);
  for (const state of ["running", "waiting", "done"] as const) {
    const open = live(state);
    assert.equal(runningCopy(past("x", NOW), [...ended, open]), open);
  }
});

test("phiên mới cùng thư mục chỉ khớp đúng mã và họ CLI, kể cả khi đổi tên hiển thị", () => {
  const first = live("running", { resumed_from: null, agent_session_id: "a", name: "custom" });
  const second = live("waiting", { resumed_from: null, agent_session_id: "b" });
  const other = live("done", { family: "codex", resumed_from: "a" });
  const unknown = live("running", { resumed_from: null });
  const sessions = [other, unknown, second, first];
  assert.equal(runningCopy(past("a", NOW), sessions), first);
  assert.equal(runningCopy(past("b", NOW), sessions), second);
  assert.equal(runningCopy(past("a", NOW, { agent: "codex" }), sessions), other);
  assert.equal(runningCopy(past("c", NOW), sessions), undefined);
  assert.equal(runningCopy(past("a", NOW), [other, unknown, second]), undefined);
});

test("mã hook mới thay thế mã đã dùng để tiếp tục", () => {
  const changed = live("done", { agent_session_id: "y" });
  assert.equal(runningCopy(past("x", NOW), [changed]), undefined);
  assert.equal(runningCopy(past("y", NOW), [changed]), changed);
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
