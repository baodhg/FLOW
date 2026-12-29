import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  import { createElement } from "react";
  import { renderToStaticMarkup } from "react-dom/server.edge";
  import { FileIcon } from "./kit/icons";
  export { fileTypeOf, shapes } from "./kit/fileTypes";
  export const draw = (props) => renderToStaticMarkup(createElement(FileIcon, props));
`,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
});
type Shape = { box: string; path: string };
const { fileTypeOf, shapes, draw } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as { fileTypeOf: (path: string) => string | undefined; shapes: Record<string, Shape>; draw: (props: { path?: string; status?: string }) => string };

test("hình chọn theo tên đúng, rồi đuôi dài nhất, rồi đầu tên", () => {
  const cases = {
    "src/main.rs": "rust",
    "ui/src/App.tsx": "react",
    "ui/src/core.ts": "typescript",
    "docs/design.md": "markdown",
    "README.md": "info",
    "ui/tsconfig.json": "tsconfig",
    "package.json": "json",
    ".gitignore": "git",
    ".env": "config",
    ".env.local": "config",
    "Dockerfile": "docker",
    "Dockerfile.dev": "docker",
    "LICENSE-MIT": "license",
    "Cargo.lock": "lock",
    ".github/workflows/ci.yml": "yml",
    "UPPER.RS": "rust",
  };
  for (const [path, type] of Object.entries(cases)) assert.equal(fileTypeOf(path), type, path);
});

test("tên lạ, tên trùng thuộc tính có sẵn và thư mục có dấu chấm không nhận nhầm hình", () => {
  for (const path of ["notes", "a.unknownkind", "constructor", "a.constructor", "__proto__", "src.rs/plain", ""]) assert.equal(fileTypeOf(path), undefined, path);
});

test("mọi hình được bảng nhắc tới đều có đường nét và khung vẽ hợp lệ", () => {
  for (const [name, { box, path }] of Object.entries(shapes)) {
    assert.match(box, /^-?[\d.]+( -?[\d.]+){3}$/, name);
    assert.match(path, /^M[-\dMLHVCSQTAZmlhvcsqtaz., ]+$/, name);
  }
});

test("icon theo loại tệp vẫn mang trạng thái Git và không có màu riêng", () => {
  const markup = draw({ path: "src/main.rs", status: "modified" });
  assert.match(markup, /^<svg class="fl-icon fl-file-type" [^>]*data-status="modified"/);
  assert.doesNotMatch(markup, /fill=|style=/);
  assert.match(draw({ path: "notes", status: "added" }), /^<svg class="fl-icon" [^>]*data-status="added"/);
  assert.equal(draw({}), draw({ path: "notes" }));
});
