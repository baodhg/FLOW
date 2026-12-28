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

test("tổng bằng đúng tổng các dòng đang hiện, bỏ dòng ngữ cảnh và tệp ngoài danh sách", async () => {
  const { lineCounts, sessionRows, sumCounts } = await import("./sessionDiff.ts");
  const rows = sessionRows(1, [{ path: "a", added: [[1, "mới"]], removed: [], problem: null }], [
    { path: "a", status: "modified", changed_at: 0, sessions: [1] },
    { path: "b", status: "modified", changed_at: 0, sessions: [1, 2] },
  ]);
  const git = ["a", "b", "c"].map((path) => ({ path, hunks: [{ lines: [{ kind: "+" }, { kind: "-" }, { kind: " " }] }] }));
  const counts = lineCounts(rows, git);
  assert.deepEqual([...counts], [["a", { added: 1, removed: 0 }], ["b", { added: 1, removed: 1 }]]);
  assert.deepEqual(sumCounts(counts), { added: 2, removed: 1 });
});

test("thiếu số dòng của một tệp thì không có tổng, tệp còn lại vẫn có số", async () => {
  const { lineCounts, sessionRows, sumCounts } = await import("./sessionDiff.ts");
  const file = { path: "a", added: [[1, "mới"]] as [number, string][], removed: [], problem: null };
  const rows = sessionRows(1, [file], [{ path: "b", status: "modified", changed_at: 0, sessions: [1] }]);
  const missing = lineCounts(rows, []);
  assert.deepEqual([...missing], [["a", { added: 1, removed: 0 }], ["b", undefined]]);
  assert.equal(sumCounts(missing), undefined);
  assert.equal(sumCounts(lineCounts(sessionRows(1, [{ ...file, problem: "Limit" }], []), [])), undefined);
});

test("một danh sách xếp theo đường dẫn, không đổi chỗ khi tệp được xác minh", async () => {
  const { sessionRows } = await import("./sessionDiff.ts");
  const changes = ["c", "a", "b"].map((path) => ({ path, status: "modified" as const, changed_at: 0, sessions: [1] }));
  const order = (verified: string[]) =>
    sessionRows(1, verified.map((path) => ({ path, added: [], removed: [], problem: null })), changes).map(({ path }) => path);
  assert.deepEqual(order([]), ["a", "b", "c"]);
  assert.deepEqual(order(["c"]), ["a", "b", "c"]);
});

test("chỉ tệp chưa xác minh trong cây nhiều phiên là ước đoán và nêu tên các phiên", async () => {
  const { guessOf, sessionRows } = await import("./sessionDiff.ts");
  const rows = sessionRows(1, [{ path: "a", added: [], removed: [], problem: null }], [
    { path: "b", status: "modified", changed_at: 0, sessions: [1, 4] },
    { path: "c", status: "modified", changed_at: 0, sessions: [1] },
  ]);
  const peers = [{ id: 1, name: "claude" }, { id: 4, name: "codex" }];
  assert.deepEqual(rows.map((row) => guessOf(row, peers)), [
    undefined, "Ước đoán theo giờ sửa · claude #1, codex #4", "Ước đoán theo giờ sửa · claude #1",
  ]);
  assert.deepEqual(rows.map((row) => guessOf(row, peers.slice(0, 1))), [undefined, undefined, undefined]);
});

test("phiên không có nhật ký trong cùng cây vẫn được tính khi xét ước đoán", async () => {
  const { diffSources } = await import("./sessionDiff.ts");
  const found = diffSources(1, "t", [
    { id: 1, name: "claude", worktree: "/t", session_diff: true },
    { id: 2, name: "agy", worktree: "/t" },
    { id: 3, name: "codex", worktree: "/khác", codex_stdio: true },
  ], [{ id: "t", path: "/t", repository_root: "/r", branch: "x" }]);
  assert.deepEqual(found?.active.peers, [{ id: 1, name: "claude" }, { id: 2, name: "agy" }]);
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
  assert.deepEqual(rows.map((row) => [row.path, row.status]), [["added", "added"], ["deleted", "deleted"], ["renamed", "renamed"]]);
});

test("Claude có kênh sửa tệp dùng chung bảng theo phiên với Codex", () => {
  const claude = {id: 19, name: "claude", worktree: "/x", codex_stdio: false, session_diff: true};
  const selected = diffSources(19, ".", [claude, ...sessions], trees);
  assert.equal(selected?.active.id, 19);
  assert.deepEqual(selected?.others.map(s => s.id), [11,12,13]);
  assert.equal(diffSources(19, ".", [{...claude,session_diff:false}], trees), undefined);
});
