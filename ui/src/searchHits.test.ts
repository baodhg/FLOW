import assert from "node:assert/strict";
import { test } from "node:test";
import { byOwner, fileSourceKey, lineParts, mergeSearchHits, nameIn, searchRequest, snippetParts } from "./searchHits.ts";
import type { ExactHit } from "./core.ts";

const hit = (path: string, line: number, start: number, end: number, text = "", repository = "."): ExactHit => ({ path, start_line: line, end_line: line, start_column: start, end_column: end, text, repository, score: 0 });

test("đánh dấu theo cột, tính theo ký tự chứ không theo đơn vị UTF-16", () => {
  assert.deepEqual(lineParts("😀 mã mã", [{ start: 3, end: 5 }, { start: 6, end: 8, isCurrent: true }]), [
    { text: "😀 " },
    { text: "mã", mark: "other" },
    { text: " " },
    { text: "mã", mark: "current" },
  ]);
  assert.deepEqual(lineParts("abc", []), [{ text: "abc" }]);
  assert.deepEqual(lineParts("abc", [{ start: 2, end: 99 }]), [{ text: "a" }, { text: "bc", mark: "other" }]);
});

test("đoạn trích bỏ lề, chỗ khớp ở xa thì cắt đầu và nói là đã cắt", () => {
  assert.deepEqual(snippetParts(hit("a", 1, 5, 8, "    foo()")), [{ text: "foo", mark: "other" }, { text: "()" }]);
  const far = snippetParts(hit("a", 1, 41, 44, `${"x".repeat(40)}foo`));
  assert.equal(far[0]!.text, `…${"x".repeat(20)}`);
  assert.deepEqual(far[1], { text: "foo", mark: "other" });
});

test("gom theo repo rồi theo tệp, giữ thứ tự của lõi và số thứ tự chung", () => {
  const hits = [hit("web/a.ts", 1, 1, 2, "", "web"), hit("web/a.ts", 4, 1, 2, "", "web"), hit("api/b.ts", 1, 1, 2, "", "api")];
  assert.deepEqual(byOwner(hits), [
    { owner: "web", count: 2, files: [{ path: "web/a.ts", indexes: [0, 1] }] },
    { owner: "api", count: 1, files: [{ path: "api/b.ts", indexes: [2] }] },
  ]);
});

test("hit dần được thay bằng trang cuối, khử trùng và giữ thứ tự ổn định", () => {
  const first = hit("a.ts", 1, 1, 2);
  const second = hit("b.ts", 2, 1, 2);
  const third = hit("c.ts", 3, 1, 2);
  const streamed = mergeSearchHits([], [second, first, first]);
  const during = mergeSearchHits([], [...streamed, third]);
  const complete = mergeSearchHits([], [first, second]);

  assert.deepEqual(streamed, [first, second]);
  assert.deepEqual(during, [first, second, third]);
  assert.deepEqual(complete, streamed);
  assert.equal(mergeSearchHits([], [third, first]).some(({ path }) => path === "b.ts"), false);
});

test("tên tệp trong cây bỏ phần đường dẫn của cây", () => {
  assert.equal(nameIn(".", "src/a.ts"), "src/a.ts");
  assert.equal(nameIn("/w/one", "/w/one/src/a.ts"), "src/a.ts");
  assert.equal(nameIn("/w/one", "/w/one-two/a.ts"), "/w/one-two/a.ts");
});

test("cùng đường dẫn chỉ dùng lại vị trí mở khi trùng cả thư mục gốc và worktree", () => {
  const source = fileSourceKey("/a", ".", "lib.rs");
  const goals = new Map([[source, 42]]);
  assert.equal(goals.get(fileSourceKey("/a", ".", "lib.rs")), 42);
  assert.equal(goals.get(fileSourceKey("/b", ".", "lib.rs")), undefined);
  assert.equal(goals.get(fileSourceKey("/a", "other", "lib.rs")), undefined);
  assert.equal(goals.get(fileSourceKey("/a", ".", "other.rs")), undefined);
});

const options = { case: false, word: false, regex: false, scope: ["."] };

test("không tìm khi thiếu thư mục gốc, chưa có phạm vi, bỏ chọn hết hoặc câu tìm trống", () => {
  assert.equal(searchRequest("/a", "lib", { ...options, scope: null }), undefined);
  assert.equal(searchRequest("/a", "lib", { ...options, scope: [] }), undefined);
  assert.equal(searchRequest(undefined, "lib", options), undefined);
  assert.equal(searchRequest("/a", "  ", options), undefined);
});

test("phân biệt nguồn tìm theo thư mục, phạm vi, từ khóa và chế độ khớp", () => {
  const source = searchRequest("/a", " lib ", options);
  assert.deepEqual(source, { root: "/a", query: "lib", options });
  assert.notDeepEqual(searchRequest("/b", "lib", options), source);
  assert.notDeepEqual(searchRequest("/a", "main", options), source);
  assert.notDeepEqual(searchRequest("/a", "lib", { ...options, scope: ["other"] }), source);
  for (const key of ["case", "word", "regex"]) {
    assert.notDeepEqual(searchRequest("/a", "lib", { ...options, [key]: true }), source);
  }
});
