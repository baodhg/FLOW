import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  export { setLanguage } from "../language";
  import { createElement } from "react";
  import { renderToStaticMarkup } from "react-dom/server.edge";
  import { GitHead } from "./GitHead";
  export const draw = (state) => renderToStaticMarkup(createElement(GitHead, { state, path: ".", agents: [], mode: "unified" }));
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
const { draw, setLanguage } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as { draw: (state: object) => string; setLanguage: (language: "en" | "vi") => void };
setLanguage("vi");

const show = (is_settled: boolean) => {
  const none = { worktree: "/repo/a", files: [], omitted: [] };
  return draw({ worktree: "/repo/a", entries: [], message: "", unread: [], data: { branch: "work", head: "abc", upstream: null, conflicts: [], secrets: [], pending: null, staged: none, unstaged: none, is_settled } });
};

test("tệp còn đang đổi thì phần đầu bảng nêu ra", () => {
  assert.match(show(false), /Tệp đang thay đổi/);
  assert.doesNotMatch(show(true), /Tệp đang thay đổi/);
});
