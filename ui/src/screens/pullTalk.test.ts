import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";
import type { CodeThread, PullEntry, PullNote, PullRequest } from "../core.ts";

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  export { setLanguage } from "../language";
  import { createElement } from "react";
  import { renderToStaticMarkup } from "react-dom/server.edge";
  import { PullTalk } from "./PullTalk";
  export const draw = (pull) => renderToStaticMarkup(createElement(PullTalk, { pull }));
`,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  loader: { ".css": "empty" },
  define: { "process.env.NODE_ENV": '"production"' },
});
const { draw, setLanguage } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as { draw: (pull: PullRequest) => string; setLanguage: (language: "en" | "vi") => void };
setLanguage("vi");

const said = (author: string | null, text: string, is_bot = false): PullNote => ({ author, is_bot, written_at: null, text });
const thread: CodeThread = { path: "src/a.ts", line: 7, is_resolved: false, is_outdated: false, code: [{ kind: "+", old_line: null, new_line: 7, text: "[redacted]" }], code_omitted: 3, code_hidden: null, notes: [said("an", "sửa dòng này"), said("chủ", "đã sửa")] };
const show = (talk: PullEntry[], text = "Mô tả", omitted = 0) => draw({
  number: 1, title: "", description: said("chủ", text), state: "open", is_draft: false, base: "main", head: "abc", merge_state: "clean", review: null,
  added: 0, removed: 0, changed_files: 0, checks: [], talk, omitted,
});
const words = (markup: string) => markup.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();

test("mô tả, bình luận, bot và từng kết quả review có loại và nhãn riêng", () => {
  const review = (verdict: string): PullEntry => ({ note: said("an", ""), verdict, threads: [] });
  const markup = show([{ note: said("máy", "xong", true), verdict: null, threads: [] }, review("commented"), review("approved"), review("changes_requested")]);
  assert.deepEqual([...markup.matchAll(/<li data-kind="(\w+)"(?: data-verdict="(\w+)")?/g)].map(([, kind, verdict]) => [kind, verdict]), [["description", undefined], ["comment", undefined], ["review", "commented"], ["review", "approved"], ["review", "changes_requested"]]);
  assert.match(words(markup), /chủ mở PR Mô tả M máy bot bình luận xong A an đã review A an đã duyệt A an yêu cầu sửa$/);
});

test("nhận xét trên mã nằm trong review, có tệp, dòng, đoạn mã và trả lời; dòng đã che không lộ", () => {
  const text = words(show([{ note: said("an", ""), verdict: "commented", threads: [thread] }]));
  assert.match(text, /đã review src\/a\.ts :7 2 3 dòng phía trên .*đã che A an sửa dòng này C chủ trả lời đã sửa/);
  assert.doesNotMatch(text, /redacted/);
});

test("chuỗi đã giải quyết thu gọn, chuỗi trên mã cũ và mã bị ẩn có nhãn", () => {
  const entry = (change: Partial<CodeThread>): PullEntry => ({ note: said(null, ""), verdict: "commented", threads: [{ ...thread, ...change }] });
  const resolved = show([entry({ is_resolved: true })]);
  assert.match(resolved, /aria-expanded="false"/);
  assert.match(words(resolved), /Tài khoản đã xoá .*Đã giải quyết 2$/);
  assert.match(words(show([entry({ is_outdated: true, code: [], code_hidden: "sensitive_path" })])), /Mã đã đổi 2 Diff ẩn: có thể chứa secret/);
});

test("nội dung GitHub dựng Markdown nhưng không thành HTML, ảnh hay liên kết bấm được", () => {
  const markup = show([], "**đậm** [chỗ này](https://evil.example/x) <img src=x onerror=alert(1)> ![ảnh](https://evil.example/y.png)\n\n- [x] xong");
  assert.match(markup, /<strong>đậm<\/strong>/);
  assert.match(markup, /data-tip="https:\/\/evil\.example\/x">chỗ này</);
  assert.match(markup, /<input type="checkbox" disabled="" checked=""\/>/);
  assert.match(markup, /&lt;img src=x/);
  assert.doesNotMatch(markup, /<(img|a|script)[ >]/);
});

test("PR không có mô tả và phần chưa lấy được nêu rõ", () => {
  assert.match(words(show([], " ", 4)), /Chưa có mô tả Còn 4 mục cũ chưa hiện$/);
});
