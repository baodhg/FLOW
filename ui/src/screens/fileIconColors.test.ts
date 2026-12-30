import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";
import type { ConflictFile, DiffFile } from "../core.ts";
import type { ChangeEntry } from "../localChanges.ts";
import type { ChangedPath } from "./reviewFile.ts";

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  const nothing = () => {};
  import { createElement } from "react";
  import { renderToStaticMarkup } from "react-dom/server.edge";
  import { LocalChanges } from "./LocalChanges";
  import { ReviewFiles } from "./ReviewFiles";
  import { changedPaths, toReviewFile } from "./reviewFile";
  import { ConflictFileRow } from "./ConflictView";
  import { TreeMark } from "./FilesPanel";
  export { changedPaths };
  export const drawMark = (own) => renderToStaticMarkup(createElement(TreeMark, { own }));
  export const drawConflict = (is_resolved) => renderToStaticMarkup(createElement(ConflictFileRow, { file: { path: "a.ts", state: "both_modified", is_resolved }, agents: [], isOpen: false, onOpen: nothing }));
  export const drawLocal = (entries) => renderToStaticMarkup(createElement(LocalChanges, { state: { entries, worktree: "/w", data: undefined, branches: undefined }, onOpen: nothing, places: {} }));
  export const drawReview = (files, waiting) => renderToStaticMarkup(createElement(ReviewFiles, { isTruncated: false, base: "main", branches: { passed: [], others: [] }, onBranch: nothing, files: files.map((file) => toReviewFile(file)), omitted: [], waiting, notedCount: () => 0, onOpen: nothing }));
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
type Omitted = NonNullable<ChangeEntry["omitted"]>;
const { drawLocal, drawReview, drawConflict, drawMark, changedPaths } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as { drawLocal: (entries: ChangeEntry[]) => string; drawReview: (files: DiffFile[], waiting: Omitted[]) => string; drawConflict: (isResolved: boolean) => string; drawMark: (own: ChangedPath) => string; changedPaths: (report: { files: DiffFile[]; omitted: Omitted[] } | undefined, conflicts?: ConflictFile[]) => ChangedPath[] };

const STATUSES = ["added", "modified", "deleted", "renamed", "untracked"] as const;
const fileOf = (status: DiffFile["status"]): DiffFile => ({ path: `${status}.ts`, status, old_path: null, hunks: [] });
const hiddenOf = (status: DiffFile["status"]): Omitted => ({ path: `${status}.lock`, status, reason: "lockfile", added: 1, removed: 0 });
const iconsOf = (markup: string) => [...markup.matchAll(/<svg[^>]*data-status="(\w+)"/g)].map(([, status]) => status);
const lettersOf = (markup: string) => [...markup.matchAll(/class="rv-letter" data-status="(\w+)"/g)].map(([, status]) => status);

test("icon tệp ở Đã stage và Chưa stage mang cùng trạng thái với chữ, kể cả tệp bị ẩn diff", () => {
  const entries = STATUSES.flatMap((status): ChangeEntry[] => [
    { key: `a${status}`, side: "staged", path: `${status}.ts`, file: fileOf(status) },
    { key: `b${status}`, side: "unstaged", path: `${status}.lock`, omitted: hiddenOf(status) },
  ]);
  const markup = drawLocal(entries);
  assert.equal(lettersOf(markup).length, 10);
  assert.deepEqual(iconsOf(markup), lettersOf(markup));
});

test("icon tệp ở So với nhánh gốc mang cùng trạng thái với chữ, kể cả tệp bị ẩn diff", () => {
  const markup = drawReview(STATUSES.map(fileOf), STATUSES.map(hiddenOf));
  assert.equal(lettersOf(markup).length, 10);
  assert.deepEqual(iconsOf(markup), lettersOf(markup));
});

test("mọi trạng thái lấy màu icon và chữ từ cùng một quy tắc", () => {
  const css = readFileSync(new URL("./review.css", import.meta.url), "utf8");
  const shared = css.split("\n").filter((line) => line.startsWith(".fl-root :is(.rv-letter, .fl-icon)"));
  for (const status of [...STATUSES, "conflict"]) assert.equal(shared.filter((line) => line.includes(`[data-status="${status}"]`) && line.includes("color: var(")).length, 1, status);
});

test("icon tệp đang xung đột cùng màu với dấu xung đột, giải quyết xong thì thôi", () => {
  assert.deepEqual(iconsOf(drawConflict(false)), ["conflict"]);
  assert.deepEqual(iconsOf(drawConflict(true)), []);
});

test("cây Tệp nhận cả tệp ẩn diff như ảnh và lockfile, bỏ tệp không rõ trạng thái", () => {
  const unknown = { ...hiddenOf("added"), path: "unknown.bin", status: null };
  const marks = changedPaths({ files: [fileOf("modified")], omitted: [hiddenOf("added"), unknown] });
  assert.deepEqual(marks.map(({ path, status }) => [path, status]), [["modified.ts", "modified"], ["added.lock", "added"]]);
  assert.deepEqual(changedPaths(undefined), []);
});

test("cây Tệp ghi xung đột thay cho trạng thái so với gốc, giải quyết xong thì trở lại", () => {
  const conflict = (path: string, is_resolved: boolean): ConflictFile => ({ path, state: "UU", is_resolved });
  const report = { files: [fileOf("modified"), fileOf("added")], omitted: [hiddenOf("modified")] };
  const marks = changedPaths(report, [conflict("modified.ts", false), conflict("modified.lock", false), conflict("added.ts", true), conflict("elsewhere.ts", false)]);
  assert.deepEqual(Object.fromEntries(marks.map(({ path, status }) => [path, status])), { "added.ts": "added", "modified.ts": "conflict", "modified.lock": "conflict", "elsewhere.ts": "conflict" });
  assert.equal(marks.length, 4);
  assert.deepEqual(changedPaths(undefined, [conflict("a.ts", false)]).map(({ status }) => status), ["conflict"]);
  const drawn = marks.map(drawMark);
  assert.equal(drawn.filter((markup) => markup.includes("lc-conflict") && markup.includes(">UU<")).length, 3);
  assert.deepEqual(drawn.flatMap(lettersOf), ["added"]);
});
