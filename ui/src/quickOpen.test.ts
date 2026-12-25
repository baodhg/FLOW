import assert from "node:assert/strict";
import { test } from "node:test";
import { filesOf, matchFiles, parseQuery, rankOf, sectionsOf } from "./quickOpen.ts";
import type { Section } from "./quickOpen.ts";

const words = (text: string) => parseQuery(text).words;
const names = (paths: string[], text: string, limit = 50) => matchFiles([{ worktree: ".", owner: "", files: filesOf(paths) }], words(text), new Set(), limit).items.map(({ file }) => file.path);

test("tách chữ tìm, số dòng và chế độ chức năng", () => {
  assert.deepEqual(parseQuery("Phiên  Mới.ts:42"), { isCommands: false, text: "Phiên  Mới.ts", words: ["phien", "moi.ts"], line: 42 });
  assert.equal(parseQuery("a.ts:42:7").line, 42);
  assert.equal(parseQuery("a.ts:42:7").text, "a.ts");
  assert.deepEqual(parseQuery("a.ts:"), { isCommands: false, text: "a.ts", words: ["a.ts"], line: undefined });
  assert.equal(parseQuery("a.ts:0").line, 1);
  assert.deepEqual(parseQuery("> đổi nền:4"), { isCommands: true, text: "đổi nền:4", words: ["doi", "nen:4"], line: undefined });
});

test("khớp đúng tên đứng trước, rồi đầu tên, trong tên, trong đường dẫn", () => {
  assert.equal(rankOf("session.ts", "src", words("session.ts")), 0);
  assert.equal(rankOf("session.ts", "src", words("sess src")), 1);
  assert.equal(rankOf("old-session.ts", "src", words("sess")), 2);
  assert.equal(rankOf("index.ts", "src/session", words("sess")), 3);
  assert.equal(rankOf("index.ts", "src", words("sess")), undefined);
  assert.deepEqual(names(["session/a.ts", "old-session.ts", "z/session.ts", "session.ts", "session"], "session"), ["session", "session.ts", "z/session.ts", "old-session.ts", "session/a.ts"]);
  assert.deepEqual(names(["src/auth/login.ts", "src/login.ts"], "auth/log"), ["src/auth/login.ts"]);
});

test("gõ không dấu vẫn khớp tên có dấu dạng tách rời", () => {
  assert.deepEqual(names(["tài liệu/Đăng nhập.md".normalize("NFD")], "dang nhap"), ["tài liệu/Đăng nhập.md".normalize("NFD")]);
});

test("đếm đủ tệp khớp dù chỉ giữ một số dòng tốt nhất", () => {
  const paths = Array.from({ length: 300 }, (_, index) => `src/${index}/item.ts`);
  const found = matchFiles([{ worktree: ".", owner: "", files: filesOf([...paths, "item"]) }], words("item"), new Set(), 5);
  assert.equal(found.total, 301);
  assert.equal(found.items.length, 5);
  assert.equal(found.items[0]!.file.path, "item");
  assert.equal(found.items[0]!.rank, 0);
});

test("tệp đã có tab không lặp lại ở nhóm Tệp", () => {
  const trees = [
    { worktree: ".", owner: "shop / main", files: filesOf(["a.ts"]) },
    { worktree: "two", owner: "two / main", files: filesOf(["a.ts"]) },
  ];
  const found = matchFiles(trees, words("a.ts"), new Set(["two/a.ts"]), 50);
  assert.deepEqual(found.items.map(({ worktree }) => worktree), ["."]);
  assert.equal(found.total, 1);
});

test("tên worktree thu hẹp được tệp nhưng một mình nó không kéo cả cây vào", () => {
  const trees = [
    { worktree: "one", owner: "shop / main", files: filesOf(["a.ts", "b.ts"]) },
    { worktree: "two", owner: "shop / agent/cart", files: filesOf(["a.ts"]) },
  ];
  assert.deepEqual(matchFiles(trees, words("cart a.ts"), new Set(), 50).items.map(({ worktree }) => worktree), ["two"]);
  assert.equal(matchFiles(trees, words("cart"), new Set(), 50).total, 0);
});

test("nhóm khớp tốt nhất đứng trước, bằng nhau thì giữ thứ tự Tab, Worktree, Repo, Tệp", () => {
  const section = (title: string, ranks: number[]): Section<number> => ({ title, total: ranks.length, items: ranks.map((rank) => ({ item: rank, rank })) });
  const order = (...sections: Section<number>[]) => sectionsOf(sections).map(({ title }) => title);
  assert.deepEqual(order(section("Tab", [3]), section("Worktree", []), section("Repo", [1]), section("Tệp", [0, 3])), ["Tệp", "Repo", "Tab"]);
  assert.deepEqual(order(section("Tab", [1]), section("Worktree", [1]), section("Tệp", [1])), ["Tab", "Worktree", "Tệp"]);
});
