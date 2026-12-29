import assert from "node:assert/strict";
import { test } from "node:test";
import { diffSources, seenMark, toggleSource, sessionRows } from "./sessionDiff.ts";

const evidence = (path: string, added = 0, removed = 0, extra = {}) => ({
  path, added: Array.from({ length: added }, (_, i): [number, string] => [i + 1, "mới"]), removed: Array.from({ length: removed }, (_, i): [number, string] => [i + 1, "cũ"]),
  added_total: added, removed_total: removed, outside: 0, others: [] as number[], problem: null as string | null, ...extra,
});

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
  assert.equal(diffSources(14,".",sessions,trees)?.active.isTracked,false);
  assert.equal(diffSources(15,".",sessions,trees),undefined);
});

test("chỉ liệt kê phiên có cây hợp lệ trong cùng repo và chọn bỏ được từng phiên", () => {
  const sources=diffSources(11,".",sessions,trees)!;
  assert.deepEqual(sources.others.map(s=>s.id),[12,13,14]);
  assert.deepEqual(toggleSource(toggleSource([],13),13),[]);
  assert.deepEqual(diffSources(11,".",sessions,trees.map(t=>t.id==="two"?{...t,repository_root:"other"}:t))?.others.map(s=>s.id),[12,14]);
});

test("hai kho trùng tên nằm ở hai thư mục khác nhau không được ghép", () => {
  const choices = trees.map((tree) => ({ ...tree, repository: "api", repository_root: tree.id === "two" ? "/b/api" : "/a/api" }));
  assert.deepEqual(diffSources(11, ".", sessions, choices)?.others.map((source) => source.id), [12, 14]);
});

test("trạng thái theo tệp lấy từ Git, thêm dòng trong tệp cũ vẫn là M", async () => {
  const { sessionRows } = await import("./sessionDiff.ts");
  const verified = [evidence("a", 1)];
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
  const rows = sessionRows(1, [evidence("a", 1)], [
    { path: "a", status: "modified", changed_at: 0, sessions: [1] },
    { path: "b", status: "modified", changed_at: 0, sessions: [1, 2] },
  ]);
  const git = ["a", "b", "c"].map((path) => ({ path, hunks: [{ lines: [{ kind: "+" }, { kind: "-" }, { kind: " " }] }] }));
  const counts = lineCounts(rows, git);
  assert.deepEqual([...counts], [["a", { added: 1, removed: 0 }], ["b", { added: 1, removed: 1 }]]);
  assert.deepEqual(sumCounts(counts), { added: 2, removed: 1 });
});

test("lockfile và dotfile có số dòng, secret và binary không tính vào tổng", async () => {
  const { lineCounts, sessionRows, sumCounts } = await import("./sessionDiff.ts");
  const rows = sessionRows(1, [], ["Cargo.lock", ".env", "a.bin", "big.min.js"].map((path) => ({ path, status: "modified" as const, changed_at: 0, sessions: [1] })));
  const hidden = (path: string, reason: string, added: number | null, removed: number | null) => ({ path, reason, status: null, added, removed });
  const omitted = [hidden("Cargo.lock", "lock_or_minified", 14, 6), hidden(".env", "sensitive_path", 1, 0), hidden("a.bin", "binary", null, null)];
  const known = lineCounts(rows.filter(({ path }) => path !== "big.min.js"), [], omitted);
  assert.deepEqual([...known], [["Cargo.lock", { added: 14, removed: 6 }]]);
  assert.deepEqual(sumCounts(known), { added: 14, removed: 6 });
  assert.equal(sumCounts(lineCounts(rows, [], [...omitted, hidden("big.min.js", "lock_or_minified", null, null)])), undefined);
});

test("thiếu số dòng của một tệp thì không có tổng, tệp còn lại vẫn có số", async () => {
  const { lineCounts, sessionRows, sumCounts } = await import("./sessionDiff.ts");
  const file = evidence("a", 1);
  const rows = sessionRows(1, [file], [{ path: "b", status: "modified", changed_at: 0, sessions: [1] }]);
  const missing = lineCounts(rows, []);
  assert.deepEqual([...missing], [["a", { added: 1, removed: 0 }], ["b", undefined]]);
  assert.equal(sumCounts(missing), undefined);
  assert.equal(sumCounts(lineCounts(sessionRows(1, [{ ...file, problem: "Unverified" }], []), [])), undefined);
  assert.deepEqual(sumCounts(lineCounts(sessionRows(1, [{ ...file, added: [], added_total: 3000, problem: "Limit" }], []), [])), { added: 3000, removed: 0 });
});

test("một danh sách xếp theo đường dẫn, không đổi chỗ khi tệp được xác minh", async () => {
  const { sessionRows } = await import("./sessionDiff.ts");
  const changes = ["c", "a", "b"].map((path) => ({ path, status: "modified" as const, changed_at: 0, sessions: [1] }));
  const order = (verified: string[]) =>
    sessionRows(1, verified.map((path) => evidence(path)), changes).map(({ path }) => path);
  assert.deepEqual(order([]), ["a", "b", "c"]);
  assert.deepEqual(order(["c"]), ["a", "b", "c"]);
});

test("ước đoán được đánh dấu khi cây nhiều phiên hoặc phiên không có nhật ký", async () => {
  const { guessOf, sessionRows } = await import("./sessionDiff.ts");
  const rows = sessionRows(1, [evidence("a")], [
    { path: "b", status: "modified", changed_at: 0, sessions: [1, 4] },
    { path: "c", status: "modified", changed_at: 0, sessions: [1] },
  ]);
  const peers = [{ id: 1, name: "claude" }, { id: 4, name: "codex" }];
  const marks = [undefined, "Ước đoán theo giờ sửa · claude #1, codex #4", "Ước đoán theo giờ sửa · claude #1"];
  assert.deepEqual(rows.map((row) => guessOf(row, { peers, isTracked: true })), marks);
  const alone = peers.slice(0, 1);
  assert.deepEqual(rows.map((row) => guessOf(row, { peers: alone, isTracked: true })), [undefined, undefined, undefined]);
  assert.equal(guessOf(rows[2]!, { peers: alone, isTracked: false }), "Ước đoán theo giờ sửa · claude #1");
});

test("tệp chỉ đoán theo giờ sửa tách khỏi phần đã xác minh của agent", async () => {
  const { sessionRows, splitGuesses } = await import("./sessionDiff.ts");
  const rows = sessionRows(1, [evidence("a", 1, 0, { outside: 3 })], [
    { path: "b", status: "modified", changed_at: 0, sessions: [1, 4] },
  ]);
  const paths = (source: Parameters<typeof splitGuesses>[1]) => Object.values(splitGuesses(rows, source)).map((part) => part.map(({ path }) => path));
  const peers = [{ id: 1, name: "claude" }, { id: 4, name: "codex" }];
  assert.deepEqual(paths({ peers, isTracked: true }), [["a"], ["b"]]);
  assert.deepEqual(paths({ peers: peers.slice(0, 1), isTracked: true }), [["a", "b"], []]);
  assert.deepEqual(paths({ peers: peers.slice(0, 1), isTracked: false }), [["a"], ["b"]]);
});

test("agent chưa được theo dõi thì nêu đúng việc cần làm", async () => {
  const { trackingOf } = await import("./sessionDiff.ts");
  const source = (family: string, isTracked = false) => ({ id: 1, isTracked, peers: [{ id: 1, name: family, family }] }) as Parameters<typeof trackingOf>[0];
  const hooks = (status: "installed" | "missing" | "error") => [{ agent: "claude" as const, status, error: null }, { agent: "codex" as const, status: "missing" as const, error: null }];
  assert.equal(trackingOf(source("claude", true), hooks("missing")), undefined);
  assert.equal(trackingOf(source("claude"), undefined), undefined);
  assert.deepEqual((["missing", "installed", "error"] as const).map((status) => trackingOf(source("claude"), hooks(status))), ["install", "new_session", "error"]);
  assert.deepEqual([trackingOf(source("agy"), undefined), trackingOf(source("codex"), hooks("missing"))], ["unsupported", "unsupported"]);
});

test("dòng đổi ngoài công cụ sửa trong tệp đã xác minh không bị giấu", async () => {
  const { guessOf, sessionRows } = await import("./sessionDiff.ts");
  const [row] = sessionRows(1, [evidence("a", 1, 0, { outside: 3 })], []);
  assert.equal(guessOf(row!, { peers: [{ id: 1, name: "claude" }], isTracked: true }), "Còn 3 dòng đổi ngoài công cụ sửa của agent");
});

test("tệp có phiên khác cùng sửa thì nêu đúng phiên còn mở, không nêu chính mình", async () => {
  const { sessionRows, sharedWith } = await import("./sessionDiff.ts");
  const peers = [{ id: 1, name: "claude" }, { id: 4, name: "codex" }];
  const rows = sessionRows(1, [evidence("a", 1, 0, { others: [4, 9] }), evidence("b", 1)], [
    { path: "b", status: "modified", changed_at: 0, sessions: [1, 4] },
    { path: "c", status: "modified", changed_at: 0, sessions: [1, 4] },
  ]);
  const codex = [{ id: 4, name: "codex #4" }];
  assert.deepEqual(rows.map((row) => sharedWith(1, row, peers)), [codex, [], codex]);
});

test("lần sửa không ghi nhận nêu tệp, lý do và phần chưa nêu tên", async () => {
  const { missedText } = await import("./sessionDiff.ts");
  assert.equal(
    missedText({ missed: [{ path: "a", reason: "Sensitive" }, { path: "b", reason: "Khác" }], missed_total: 5 }),
    "a: có dòng có thể chứa secret\nb: không xác minh được\nCòn 3",
  );
});

test("thư mục không có Git không dùng bảng theo phiên của Git", async () => {
  const { diffSources } = await import("./sessionDiff.ts");
  const session = { id: 1, name: "claude", worktree: "/plain" };
  assert.equal(diffSources(1, "plain", [session], [{ kind: "folder", id: "plain", path: "/plain", branch: null }]), undefined);
});

test("phiên không có nhật ký trong cùng cây vẫn được tính khi xét ước đoán", async () => {
  const { diffSources } = await import("./sessionDiff.ts");
  const found = diffSources(1, "t", [
    { id: 1, name: "claude", worktree: "/t", session_diff: true },
    { id: 2, name: "agy", worktree: "/t" },
    { id: 3, name: "codex", worktree: "/khác", codex_stdio: true },
  ], [{ id: "t", path: "/t", repository_root: "/r", branch: "x" }]);
  assert.deepEqual(found?.active.peers, [{ id: 1, name: "claude", family: undefined, isTracked: true }, { id: 2, name: "agy", family: undefined, isTracked: false }]);
});

import { watchVisibleDiff } from "./sessionDiff.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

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
    ...evidence(status), status,
  }));
  const rows = sessionRows(11, files, [{ path: "added", status: "untracked", changed_at: 0, sessions: [] }]);
  assert.deepEqual(rows.map((row) => [row.path, row.status]), [["added", "added"], ["deleted", "deleted"], ["renamed", "renamed"]]);
});

test("Claude có kênh sửa tệp dùng chung bảng theo phiên với Codex", () => {
  const claude = {id: 19, name: "claude", worktree: "/x", codex_stdio: false, session_diff: true};
  const selected = diffSources(19, ".", [claude, ...sessions], trees);
  assert.equal(selected?.active.id, 19);
  assert.deepEqual(selected?.others.map(s => s.id), [11,12,13,14]);
  assert.equal(diffSources(19, ".", [{...claude,session_diff:false}], trees)?.active.isTracked, false);
});

test("cùng một tệp ở hai nhánh là hai dòng riêng khi chọn xem", async () => {
  const { rowKey } = await import("./sessionDiff.ts");
  const keys = [rowKey("a"), rowKey("a", "feat/a"), rowKey("a", "feat/b"), rowKey("b", "feat/a")];
  assert.equal(new Set(keys).size, 4);
});

test("tệp đã xem hiện lại là chưa xem khi nội dung đổi", () => {
  const row = (extra = {}) => ({ path: "a.ts", status: "modified" as const, sessions: [1], verified: evidence("a.ts", 1, 1, extra) });
  assert.equal(seenMark(row()), seenMark(row()));
  assert.notEqual(seenMark(row()), seenMark(row({ added: [[1, "khác"]] })));
  assert.notEqual(seenMark(row()), seenMark(row({ outside: 1 })));
  const guessed = (changed_at: number) => ({ path: "a.ts", status: "modified" as const, sessions: [1], changed_at });
  assert.notEqual(seenMark(guessed(1)), seenMark(guessed(2)));
});

test("hai khung hỏi cùng lúc thì đọc một lần, hỏi sau thì đọc lại", async () => {
  const { shareInTick } = await import("./sessionDiff.ts");
  let reads = 0;
  const waiting: (() => void)[] = [];
  const read = shareInTick((worktree: string) => { reads += 1; const turn = reads; return new Promise<string>((done) => waiting.push(() => done(`${worktree} ${turn}`))); });
  const first = [read("a"), read("a"), read("b")];
  assert.equal(reads, 2);
  await new Promise((done) => setTimeout(done, 1));
  const later = read("a");
  assert.equal(reads, 3);
  waiting.forEach((done) => done());
  assert.deepEqual(await Promise.all([...first, later]), ["a 1", "a 1", "b 2", "a 3"]);
});
