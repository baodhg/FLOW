import assert from "node:assert/strict";
import { test } from "node:test";
import { diffSources, toggleSource, sessionRows } from "./sessionDiff.ts";

const sessions = [
  { id: 11, name: "codex", worktree: "/x", codex_stdio: true },
  { id: 12, name: "codex", worktree: "/x", codex_stdio: true },
  { id: 13, name: "codex", worktree: "/y", codex_stdio: true },
  { id: 14, name: "codex", worktree: "/x", codex_stdio: false },
  { id: 15, name: "codex", worktree: "/outside", codex_stdio: true },
];
const trees = [
  {id:".", path:"/x", repository_root:"repo", branch:"x"},
  {id:"two", path:"/y", repository_root:"repo", branch:"y"},
  {id:null, path:"/outside", repository_root:"repo", branch:"outside"},
];

test("đổi tab cùng cây đổi đúng phiên và không tự ghép với phiên khác", () => {
  assert.equal(diffSources(11,".",sessions,trees)?.active.id,11);
  assert.equal(diffSources(12,".",sessions,trees)?.active.id,12);
  assert.equal(diffSources(13,".",sessions,trees),undefined);
  assert.equal(diffSources(14,".",sessions,trees),undefined);
  assert.equal(diffSources(15,".",sessions,trees),undefined);
});

test("chỉ liệt kê phiên có cây hợp lệ trong cùng repo và chọn bỏ được từng phiên", () => {
  const sources=diffSources(11,".",sessions,trees)!;
  assert.deepEqual(sources.others.map(s=>s.id),[12,13]);
  assert.deepEqual(toggleSource(toggleSource([],13),13),[]);
  assert.deepEqual(diffSources(11,".",sessions,trees.map(t=>t.id==="two"?{...t,repository_root:"other"}:t))?.others.map(s=>s.id),[12]);
});

test("hai kho trùng tên nằm ở hai thư mục khác nhau không được ghép", () => {
  const choices = trees.map((tree) => ({ ...tree, repository: "api", repository_root: tree.id === "two" ? "/b/api" : "/a/api" }));
  assert.deepEqual(diffSources(11, ".", sessions, choices)?.others.map((source) => source.id), [12]);
});

test("trạng thái theo tệp lấy từ Git, thêm dòng trong tệp cũ vẫn là M", async () => {
  const { sessionRows } = await import("./sessionDiff.ts");
  const verified = [{path:"a", added:[[1,"new"]] as [number,string][], removed:[], problem:null}];
  const paths = (["modified","added","deleted","untracked"] as const).map((status,i)=>({path:"abcd"[i]!,status,sessions:i===3?[12]:[11,12],changed_at:1}));
  const rows = sessionRows(11,verified,paths);
  assert.deepEqual(rows.map(row=>[row.path,row.status,!!row.verified]),[["a","modified",true],["b","added",false],["c","deleted",false]]);
  assert.equal(sessionRows(11,verified,[])[0]?.status,"modified");
  assert.equal(sessionRows(11,[],paths)[0]?.sessions.length,2);
});

test("danh sách ghi đổi tên nhưng bản so sánh ghi thêm thì chi tiết giữ trạng thái của bản so sánh", async () => {
  const { detailStatus } = await import("./sessionDiff.ts");
  assert.deepEqual(detailStatus("renamed", "added"), { status: "added", changed: true });
  assert.deepEqual(detailStatus("modified", undefined), { status: "modified", changed: false });
});

test("tổng số dòng chỉ tính các tệp hiển thị, ưu tiên dòng đã xác minh và bỏ dòng ngữ cảnh", async () => {
  const { fileTotals, sessionRows } = await import("./sessionDiff.ts");
  const files = [{ path: "a", added: [[1, "mới"]] as [number, string][], removed: [], problem: null as string | null }];
  const rows = sessionRows(1, files, [{path:"b", status:"modified", changed_at:0, sessions:[1,2]}]);
  const git = ["a","b","c"].map(path => ({ path, hunks:[{lines:[{kind:"+"},{kind:"-"},{kind:" "}]}] }));
  assert.deepEqual(fileTotals(rows, git), { verified: { added: 1, removed: 0 }, git: { added: 1, removed: 1 } });
  assert.deepEqual(fileTotals(rows, []), { verified: { added: 1, removed: 0 }, git: undefined });
  rows.push(...sessionRows(1, [{ ...files[0]!, path: "d" }], []));
  files[0]!.problem = "unavailable";
  assert.deepEqual(fileTotals(rows, git), { verified: undefined, git: { added: 1, removed: 1 } });
});

test("một dòng đã xác minh không cộng với mười dòng Git của hai phiên", async () => {
  const { fileTotals, sessionRows } = await import("./sessionDiff.ts");
  const rows = sessionRows(1, [{ path: "a", added: [[1, "mới"]], removed: [], problem: null }], [
    { path: "a", status: "modified", changed_at: 1, sessions: [1] },
    { path: "b", status: "renamed", changed_at: 1, sessions: [1, 2] },
  ]);
  const git = ["a", "b"].map(path => ({ path, hunks: [{ lines: Array(10).fill({ kind: "+" }) }] }));
  assert.deepEqual(fileTotals(rows, git), { verified: { added: 1, removed: 0 }, git: { added: 10, removed: 0 } });
  const deleted = sessionRows(1, [], [{ path: "b", status: "deleted", changed_at: 2, sessions: [1, 2] }]);
  assert.deepEqual(fileTotals(deleted, [{ path: "b", hunks: [{ lines: [{ kind: "-" }] }] }]), {
    verified: undefined, git: { added: 0, removed: 1 },
  });
});

import { watchVisibleDiff } from "./sessionDiff.ts";

test("đọc lại cùng tệp khi đang xem, dừng khi ẩn hoặc đóng và bỏ kết quả muộn", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  let visible = true;
  let reads = 0;
  const values: number[] = [];
  const stop = watchVisibleDiff(() => visible, async () => ++reads, (value) => values.push(value), assert.fail);
  await Promise.resolve();
  visible = false;
  t.mock.timers.tick(3000);
  assert.equal(reads, 1);
  visible = true;
  t.mock.timers.tick(3000);
  await Promise.resolve();
  t.mock.timers.tick(3000);
  stop();
  await Promise.resolve();
  t.mock.timers.tick(3000);
  assert.deepEqual(values, [1, 2]);
  assert.equal(reads, 3);
});

test("bốn phiên cùng cây và mốc chỉ đọc Git một lần, không giữ kết quả khi đã xong", async () => {
  const { shareDiffReads } = await import("./sessionDiff.ts");
  let calls = 0;
  const read = shareDiffReads(async (tree: string) => tree + ++calls);
  const all = Array.from({ length: 4 }, () => read("x", "rev1"));
  assert.deepEqual(await Promise.all(all), ["x1", "x1", "x1", "x1"]);
  assert.equal(await read("x", "rev1"), "x2");
});

test("không chia sẻ giữa cây, mốc hoặc bảng khác và không giữ lỗi", async () => {
  const { shareDiffReads } = await import("./sessionDiff.ts");
  let calls = 0;
  const load = async (_tree: string) => {
    if (++calls === 1) throw new Error("offline");
    return calls;
  };
  const read = shareDiffReads(load);
  const bad = Promise.allSettled([read("x", "1"), read("x", "1")]);
  const other = [read("y", "1"), read("x", "2"), shareDiffReads(load)("x", "1")];
  assert.deepEqual((await bad).map((entry) => entry.status), ["rejected", "rejected"]);
  assert.deepEqual(await Promise.all(other), [2, 3, 4]);
  assert.equal(await read("x", "1"), 5);
});

test("giữ loại thay đổi của phiên khi Git đã sạch hoặc thấy tệp chưa theo dõi", () => {
  const files = (["deleted", "renamed", "added"] as const).map((status) => ({
    path: status, status, added: [], removed: [], problem: null,
  }));
  const rows = sessionRows(11, files, [{ path: "added", status: "untracked", changed_at: 0, sessions: [] }]);
  assert.deepEqual(rows.map((row) => row.status), ["deleted", "renamed", "added"]);
});

test("Claude có kênh sửa tệp dùng chung bảng theo phiên với Codex", () => {
  const claude = {id: 19, name: "claude", worktree: "/x", codex_stdio: false, session_diff: true};
  const selected = diffSources(19, ".", [claude, ...sessions], trees);
  assert.equal(selected?.active.id, 19);
  assert.deepEqual(selected?.others.map(s => s.id), [11,12,13]);
  assert.equal(diffSources(19, ".", [{...claude,session_diff:false}], trees), undefined);
});
