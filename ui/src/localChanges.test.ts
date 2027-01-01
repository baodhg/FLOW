import assert from "node:assert/strict";
import { test } from "node:test";
import type { DiffFile, DiffReport, LocalChanges } from "./core.ts";
import type { DiffRow } from "./kit/diffRows.ts";
import { canIgnore, commitBlocker, commitChoices, continueBlocker, foreignStaged, entriesOf, linesPick, menuInputOf, nearestKey, ownPicks, wholePick } from "./localChanges.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const file = (path: string, old_path: string | null = null): DiffFile => ({ path, old_path, status: old_path ? "renamed" : "modified", hunks: [] });
const report = (files: DiffFile[], omitted: DiffReport["omitted"] = []): DiffReport => ({ worktree: "/r", base_branch: "", merge_base: "", files, omitted, redacted_lines: 0, truncated: false });
const row = (kind: DiffRow["kind"], line: number, text: string | null): DiffRow => ({ kind, hunk: 0, text, ...(kind === "removed" ? { oldNumber: line } : { newNumber: line }) });

test("danh sách gồm cả tệp Git bỏ qua khi hiện diff, xếp theo đường dẫn", () => {
  const entries = entriesOf("unstaged", report([file("b.ts"), file("d.ts", "c.ts")], [{ path: "Cargo.lock", reason: "lock_or_minified" }]), { "d.ts": "bản đã xem" });
  assert.deepEqual(entries.map(({ path, omitted }) => [path, omitted?.reason]), [["Cargo.lock", "lock_or_minified"], ["b.ts", undefined], ["d.ts", undefined]]);
  assert.deepEqual(wholePick(entries[2]!), { path: "d.ts", old_path: "c.ts", seen: "bản đã xem", lines: null });
});

test("chọn dòng bỏ dòng ngữ cảnh và dòng đã che", () => {
  const rows = [row("context", 1, "a"), row("removed", 2, "b"), row("added", 2, "B"), row("added", 3, null), row("added", 4, "C")];
  assert.deepEqual(linesPick("a.ts", rows, (index) => index < 4), { path: "a.ts", old_path: null, seen: null, lines: { removed: [[2, "b"]], added: [[2, "B"]] } });
  assert.equal(linesPick("a.ts", rows, (index) => index === 3), undefined);
});

test("cherry-pick và revert không còn gì để commit thì khoá Continue và chỉ sang Skip", () => {
  const changes = { staged: report([]), conflicts: [], pending: "revert" } as unknown as LocalChanges;
  const blocked = (data: Partial<LocalChanges>) => continueBlocker({ ...changes, ...data });
  const empty = { reason: "Không còn gì để commit, dùng Skip", isEmpty: true };
  assert.deepEqual([blocked({}), blocked({ pending: "cherry_pick" })], [empty, empty]);
  assert.deepEqual([blocked({ pending: "merge" }), blocked({ pending: "rebase" })], [undefined, undefined]);
  assert.equal(blocked({ staged: report([file("a.ts")]) }), undefined);
  assert.equal(blocked({ staged: report([], [{ path: "Cargo.lock", reason: "lock_or_minified" }]) }), undefined);
  assert.equal(blocked({ staged: { ...report([]), truncated: true } }), undefined);
  assert.deepEqual(blocked({ conflicts: ["a.ts"] }), { reason: "Còn tệp xung đột", isEmpty: false });
});

test("phần của một agent chỉ gồm dòng của nó và nêu tệp còn dòng không xác minh được", () => {
  const files = [
    { file: file("a.ts"), rows: [row("removed", 2, "b"), row("added", 2, "một"), row("added", 3, "hai")] },
    { file: file("b.ts"), rows: [row("added", 1, "hai"), row("added", 2, null)] },
    { file: file("c.ts"), rows: [row("added", 1, "người")] },
  ];
  const authored = [
    { id: 1, path: "a.ts", removed: [[2, "b"]] as [number, string][], added: [[2, "một"]] as [number, string][], isPartial: false },
    { id: 2, path: "a.ts", removed: [], added: [[3, "hai"]] as [number, string][], isPartial: false },
    { id: 2, path: "b.ts", removed: [], added: [[1, "hai"]] as [number, string][], isPartial: false },
  ];
  assert.deepEqual(ownPicks(1, files, authored, {}), { picks: [{ path: "a.ts", old_path: null, seen: null, lines: { removed: [[2, "b"]], added: [[2, "một"]] } }], left: [] });
  assert.deepEqual(ownPicks(2, files, authored, {}), { picks: [
    { path: "a.ts", old_path: null, seen: null, lines: { removed: [], added: [[3, "hai"]] } },
    { path: "b.ts", old_path: null, seen: null, lines: { removed: [], added: [[1, "hai"]] } },
  ], left: ["b.ts"] });
  assert.deepEqual(ownPicks(1, files, authored, {}, ["c.ts", "đã-commit.ts"]).left, ["c.ts"]);
  assert.deepEqual(ownPicks(2, files.slice(0, 1), authored, {}, [".env"], ["b.ts", ".env", "Cargo.lock"]).left, ["b.ts", ".env"]);
});

test("nêu lý do chưa commit được", () => {
  const changes: LocalChanges = { branch: "main", head: "1", upstream: null, ahead: 0, behind: 0, pending: null, conflicts: [], staged_revision: "r", staged: report([file("a.ts")]), unstaged: report([]), stamps: {} };
  assert.equal(commitBlocker(changes, "feat: a"), undefined);
  assert.equal(commitBlocker({ ...changes, is_settled: false }, "feat: a"), undefined);
  assert.equal(commitBlocker({ ...changes, is_settled: false, staged_revision: null }, "feat: a"), "Tệp đang thay đổi, đang đọc lại");
  assert.equal(commitBlocker(changes, "  "), "Chưa có nội dung commit");
  assert.equal(commitBlocker({ ...changes, staged: report([]) }, "a"), "Chưa stage tệp nào");
  assert.equal(commitBlocker({ ...changes, conflicts: ["a.ts"] }, "a"), "Còn tệp xung đột");
});

test("tệp đang xem rời danh sách thì chuyển sang tệp kế cùng phía", () => {
  const entries = [...entriesOf("staged", report([file("s.ts")])), ...entriesOf("unstaged", report([file("a.ts"), file("b.ts")]))];
  assert.equal(nearestKey(entries, "unstaged", 1), entries[2]!.key);
  assert.equal(nearestKey(entries, "unstaged", 5), entries[2]!.key);
  assert.equal(nearestKey(entries.slice(0, 1), "unstaged", 0), entries[0]!.key);
  assert.equal(nearestKey([], "unstaged", 0), undefined);
});

test("thêm vào gitignore được cho tệp untracked và secret đang track, không cho chính gitignore", () => {
  const omitted = (path: string, reason: string, status: DiffFile["status"]) => ({ path, reason, status, added: null, removed: null });
  const files = [{ path: "mới.log", status: "untracked" }, { path: ".gitignore", status: "untracked" }, { path: "a.ts", status: "modified" }] as DiffFile[];
  const report = { files, omitted: [omitted(".env", "sensitive_path", "modified"), omitted("cũ.pem", "sensitive_path", "deleted"), omitted("Cargo.lock", "lock_or_minified", "modified")] };
  const entries = entriesOf("unstaged", report as unknown as Parameters<typeof entriesOf>[1]);
  assert.deepEqual(entries.filter(canIgnore).map(({ path }) => path), [".env", "mới.log"]);
});

test("menu tệp biết phía stage, bản HEAD và đường dẫn trước khi đổi tên", () => {
  const entries = [...entriesOf("staged", report([file("mới.ts", "cũ.ts")])), ...entriesOf("unstaged", report([file("mới.ts"), { ...file("lạ.ts"), status: "untracked" }]))];
  const renamed = menuInputOf(entries, { path: "mới.ts" });
  assert.deepEqual([renamed.canStage, renamed.canUnstage, renamed.canDiscard, renamed.headPath], [true, true, true, "cũ.ts"]);
  const fresh = menuInputOf(entries, { path: "lạ.ts", owner: "claude #1" });
  assert.deepEqual([fresh.canIgnore, fresh.headPath, fresh.owner], [true, undefined, "claude #1"]);
  const committed = menuInputOf(entries, { path: "xong.ts", status: "deleted" });
  assert.deepEqual([committed.canStage, committed.canDiscard, committed.isDeleted, committed.headPath], [false, false, true, "xong.ts"]);
});

test("agent không còn dòng nào trong tệp thì không stage hay bỏ được, vẫn unstage được", () => {
  const entries = [...entriesOf("staged", report([file("a.ts")])), ...entriesOf("unstaged", report([file("a.ts")]))];
  const spent = menuInputOf(entries, { path: "a.ts", owner: "claude #1", hasNoOwnLines: true });
  assert.deepEqual([spent.canStage, spent.canDiscard, spent.canUnstage], [false, false, true]);
});

test("tệp mới do một agent viết trọn thì stage hay bỏ cả tệp, có dòng lạ thì chỉ dòng của agent", () => {
  const fresh = { ...file("a.ts"), status: "untracked" as const };
  const authored = [{ id: 1, path: "a.ts", removed: [], added: [[1, "một"]] as [number, string][], isPartial: false }];
  const lines = [row("added", 1, "một")];
  const [taken] = ownPicks(1, [{ file: fresh, rows: lines }], authored, { [fresh.path]: "bản đã xem" }).picks;
  assert.deepEqual([taken!.lines, taken!.seen], [null, "bản đã xem"]);
  assert.deepEqual(ownPicks(1, [{ file: fresh, rows: [...lines, row("added", 2, "lạ")] }], authored, {}).picks[0]!.lines, { removed: [], added: [[1, "một"]] });
});

test("nêu tệp đã stage sẵn có dòng không phải của agent, kể cả khi dòng đã lệch số vì phần chưa stage", () => {
  const staged = (path: string, lines: DiffRow[]) => ({ file: file(path), rows: lines });
  const unstaged = [{ file: file("a.ts"), rows: [row("added", 1, "chèn"), row("removed", 4, "cũ"), row("added", 5, "mới")] }];
  const authored = [
    { id: 1, path: "a.ts", removed: [[2, "b"]] as [number, string][], added: [[3, "B"]] as [number, string][], isPartial: false },
    { id: 2, path: "b.ts", removed: [], added: [[1, "hai"]] as [number, string][], isPartial: false },
  ];
  const own = staged("a.ts", [row("removed", 2, "b"), row("added", 2, "B")]);
  assert.deepEqual(foreignStaged(1, [own], unstaged, authored), []);
  assert.deepEqual(foreignStaged(1, [own, staged("b.ts", [row("added", 1, "hai")]), staged("c.ts", [row("added", 1, "x")])], unstaged, authored, ["img.png"]), ["b.ts", "c.ts", "img.png"]);
  assert.deepEqual(foreignStaged(1, [staged("a.ts", [row("added", 2, "B"), row("added", 5, "lạ")])], unstaged, authored), ["a.ts"]);
});

test("menu Commit khoá đúng mục và nêu lý do", () => {
  const changes = { staged: report([file("a.ts")]), staged_revision: "1", conflicts: [], head: "abc", upstream: "origin/a", is_pushed: false, pending: null } as unknown as LocalChanges;
  const blocked = (data: Partial<LocalChanges>, message: string, isOwn = false) => Object.fromEntries(commitChoices({ ...changes, ...data }, message, isOwn, "github.com/o/r").map(({ id, blocker }) => [id, blocker]));
  assert.deepEqual(blocked({}, "x"), { amend: undefined, push: undefined, sync: undefined, pull_request: undefined });
  assert.equal(blocked({}, "").amend, undefined);
  assert.deepEqual(Object.values(blocked({ is_settled: false, staged_revision: null }, "x")), Array(4).fill("Tệp đang thay đổi, đang đọc lại"));
  assert.equal(blocked({}, "").push, "Chưa có nội dung commit");
  assert.equal(blocked({ staged: report([]) }, "đổi tên").amend, undefined);
  assert.equal(blocked({ staged: report([]) }, "").amend, "Chưa có gì để amend");
  assert.equal(blocked({ is_pushed: true }, "x").amend, "Commit cuối đã push");
  assert.equal(blocked({ pending: "merge" }, "x").amend, "Đang merge hoặc rebase");
  assert.equal(blocked({ upstream: null }, "x").sync, "Chưa có upstream");
  assert.equal(commitChoices(changes, "x", false, undefined).find(({ id }) => id === "push")!.blocker, "Repo chưa có remote");
});
