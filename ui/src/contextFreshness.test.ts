import assert from "node:assert/strict";
import { test } from "node:test";
import { contextText } from "./agentWorkflow.ts";
import type { ContextAttachment } from "./agentWorkflow.ts";
import { currentContext, keepPicked, recheckContext } from "./contextFreshness.ts";
import type { LocalChanges } from "./core.ts";

const numbered = (count: number) => Array.from({ length: count }, (_, index) => `line ${index + 1}`);
const FILE = numbered(200);
const picked = (first: number, last: number, extra: Partial<ContextAttachment> = {}): ContextAttachment => ({ worktree: "/repo/a", label: "a.ts", first, lines: FILE.slice(first - 1, last), file: "a.ts", ...extra });
const recheck = async (attachment: ContextAttachment, now: string[]) => {
  const { attachments, stale } = await recheckContext([attachment], async () => now);
  return { attachment: attachments[0]!, stale: stale[0] };
};

test("đoạn còn nguyên thì gửi như cũ, kể cả khi tệp đổi ở chỗ khác", async () => {
  const { attachment, stale } = await recheck(picked(40, 60), FILE.with(150, "edited"));
  assert.equal(stale, undefined);
  assert.deepEqual(attachment, picked(40, 60));
});

test("đoạn bị đẩy xuống thì cập nhật số dòng, không hỏi", async () => {
  const { attachment, stale } = await recheck(picked(40, 60), ["new", "new", "new", ...FILE]);
  assert.equal(stale, undefined);
  assert.deepEqual([attachment.first, attachment.lines], [43, FILE.slice(39, 60)]);
});

test("nội dung đoạn đổi thì hỏi, bản mới lấy đúng chỗ dù tệp cũng bị đẩy dòng", async () => {
  const { attachment, stale } = await recheck(picked(40, 60), ["new", "new", ...FILE.with(49, "edited by another agent")]);
  assert.deepEqual(attachment, picked(40, 60));
  assert.equal(stale?.index, 0);
  assert.equal(stale?.current?.first, 42);
  assert.deepEqual(stale?.current?.lines, FILE.slice(39, 60).with(10, "edited by another agent"));
});

test("đoạn trùng ở nhiều chỗ thì không đoán dòng mới mà hỏi", async () => {
  const { stale } = await recheck({ ...picked(5, 5), lines: ["}"] }, ["a", "}", "b", "c", "d", "}"]);
  assert.equal(stale?.current?.first, 5);
  assert.deepEqual(stale?.current?.lines, ["d"]);
});

test("đoạn trùng ở chỗ khác nhưng vẫn còn tại chỗ cũ thì giữ chỗ cũ", async () => {
  const { attachment, stale } = await recheck({ ...picked(2, 2), lines: ["}"] }, ["a", "}", "b", "}"]);
  assert.equal(stale, undefined);
  assert.equal(attachment.first, 2);
});

test("kèm cả tệp thì chỉ hỏi khi phần được gửi đổi, số dòng bị cắt theo tệp mới", async () => {
  const whole = picked(1, 200, { isWhole: true });
  const grown = await recheck(whole, [...FILE, "tail"]);
  assert.equal(grown.stale, undefined);
  assert.match(contextText(grown.attachment), /121 omitted lines/);
  const edited = await recheck(whole, FILE.with(3, "edited"));
  assert.equal(edited.stale?.current?.lines.length, 200);
});

test("tệp không đọc được thì hỏi và nêu nguyên nhân, không gửi lặng lẽ", async () => {
  const { attachments, stale } = await recheckContext([picked(1, 3)], async () => { throw new Error("file is gone"); });
  assert.deepEqual(attachments, [picked(1, 3)]);
  assert.deepEqual(stale, [{ index: 0, problem: "file is gone" }]);
});

test("tệp ngắn hơn đoạn đã chọn thì bản mới rỗng và vẫn hỏi", async () => {
  const { stale } = await recheck(picked(40, 60), FILE.slice(0, 10));
  assert.deepEqual(stale?.current?.lines, []);
});

test("người dùng giữ bản cũ thì không hỏi lại và bản gửi nói rõ tệp đã đổi", async () => {
  const kept = keepPicked(picked(40, 60));
  const { attachment, stale } = await recheck(kept, FILE.with(49, "edited"));
  assert.equal(stale, undefined);
  assert.match(contextText(attachment), /file no longer matches this excerpt/);
  assert.doesNotMatch(contextText(picked(40, 60)), /no longer matches/);
});

const NO_CHANGES = { worktree: "/repo/a", base_branch: "", merge_base: "", files: [], omitted: [], redacted_lines: 0, truncated: false };
const tree = (branch: string, head: string): LocalChanges => ({ branch, head: head.repeat(40), upstream: null, ahead: 0, behind: 0, is_pushed: false, pending: null, rebasing: null, conflicts: [], staged_revision: null, staged: NO_CHANGES, unstaged: NO_CHANGES, stamps: {}, secrets: [], is_settled: true });
const gitLine = (attachment: ContextAttachment) => contextText(attachment).split("\n")[1];

test("giữ bản cũ thì ghi commit lúc đoạn còn khớp, không ghi commit lúc gửi", async () => {
  const opened = await currentContext([picked(40, 60)], async () => FILE, async () => tree("one", "a"));
  const edited = FILE.with(49, "edited");
  const asked = await currentContext(opened.attachments, async () => edited, async () => tree("two", "b"));
  assert.equal(asked.stale.length, 1);
  const sent = await currentContext([keepPicked(asked.attachments[0]!)], async () => edited, async () => tree("two", "b"));
  assert.deepEqual(sent.stale, []);
  assert.equal(gitLine(sent.attachments[0]!), "Git when this excerpt last matched the file: branch one, commit aaaaaaaaaaaa; Git reports no uncommitted changes in this file.");
});

test("chưa từng khớp lúc đọc Git thì nói không rõ commit", async () => {
  const edited = FILE.with(49, "edited");
  const asked = await currentContext([picked(40, 60)], async () => edited, async () => tree("two", "b"));
  assert.equal(asked.attachments[0]!.origin, undefined);
  assert.equal(gitLine(keepPicked(asked.attachments[0]!)), "Git: the commit this excerpt came from is not known.");
});

test("đoạn còn khớp hoặc người dùng chọn bản hiện tại thì ghi commit lúc gửi", async () => {
  const opened = await currentContext([picked(40, 60)], async () => FILE, async () => tree("one", "a"));
  const same = await currentContext(opened.attachments, async () => FILE, async () => tree("two", "b"));
  assert.match(gitLine(same.attachments[0]!)!, /^Git: branch two, commit b{12};/);
  const edited = FILE.with(49, "edited");
  const asked = await currentContext(opened.attachments, async () => edited, async () => tree("two", "b"));
  const used = await currentContext([asked.stale[0]!.current!], async () => edited, async () => tree("two", "b"));
  assert.match(gitLine(used.attachments[0]!)!, /^Git: branch two, commit b{12};/);
});

test("agent sửa và commit giữa lúc đọc tệp và đọc Git thì hỏi, không ghép đoạn cũ với commit mới", async () => {
  let lines = FILE;
  const { attachments, stale } = await currentContext([picked(40, 60)], async () => lines, async () => {
    lines = FILE.with(49, "edited");
    return tree("one", "b");
  });
  assert.equal(stale.length, 1);
  assert.equal(attachments[0]!.origin, undefined);
});

test("đoạn terminal, log và bản cũ không gắn tệp thì không đọc đĩa", async () => {
  const { file: _, ...terminal } = picked(1, 2);
  const { attachments, stale } = await recheckContext([terminal], async () => assert.fail("read"));
  assert.deepEqual([attachments, stale], [[terminal], []]);
});
