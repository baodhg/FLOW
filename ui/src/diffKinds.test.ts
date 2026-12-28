import assert from "node:assert/strict";
import { test } from "node:test";
import type { DiffHunk } from "./core.ts";
import { imagesOf, isSubmodule } from "./diffKinds.ts";

const hunk = (...texts: string[]): DiffHunk => ({ header: "@@ -1 +1 @@", lines: texts.map((text, index) => ({ kind: index === 0 ? "-" : "+", old_line: 1, new_line: 1, text })) });

test("chỉ coi là ảnh khi Git không hiện nội dung và đuôi là ảnh đọc được", () => {
  const omitted = [
    { path: "a/Logo.PNG", reason: "binary" },
    { path: "mới.webp", reason: "not_text" },
    { path: "to.jpeg", reason: "too_large" },
    { path: ".secret/a.png", reason: "hidden" },
    { path: "app.wasm", reason: "binary" },
  ];
  assert.deepEqual(imagesOf({ omitted }).map(({ path }) => path), ["a/Logo.PNG", "mới.webp", "to.jpeg"]);
});

test("nhận ra con trỏ submodule, không nhầm với tệp thường", () => {
  const pointer = (letter: string) => `Subproject commit ${letter.repeat(40)}`;
  assert.equal(isSubmodule({ hunks: [hunk(pointer("a"), pointer("b"))] }), true);
  assert.equal(isSubmodule({ hunks: [hunk(pointer("a"), "chữ khác")] }), false);
  assert.equal(isSubmodule({ hunks: [] }), false);
  assert.equal(isSubmodule(undefined), false);
});
