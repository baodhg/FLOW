import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { build, buildSync } from "esbuild";
import { FakeElement, installFakeDom } from "./fakeDom.ts";

const page = installFakeDom();
const { outputFiles } = buildSync({
  stdin: {
    contents: `
  export { setLanguage } from "../language";
  export { createElement } from "react";
  export { flushSync } from "react-dom";
  export { createRoot } from "react-dom/client";
  export { RenderBoundary, WindowBoundary } from "./RenderBoundary";
`,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
});
type Props = Record<string, unknown>;
interface Screens {
  setLanguage: (language: "en" | "vi") => void;
  createElement: (component: unknown, props: Props | null, ...children: unknown[]) => unknown;
  flushSync: (run: () => void) => void;
  createRoot: (host: FakeElement, options: Props) => { render: (element: unknown) => void };
  RenderBoundary: unknown;
  WindowBoundary: unknown;
}
const { setLanguage, createElement, flushSync, createRoot, RenderBoundary, WindowBoundary } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as Screens;
setLanguage("vi");

function mount(element: unknown) {
  const host = page.createElement("div");
  const root = createRoot(host, { onCaughtError: () => undefined });
  const render = (next: unknown) => flushSync(() => root.render(next));
  render(element);
  return { host, render };
}
const settled = () => new Promise((resolve) => setTimeout(resolve, 20));
const plain = async (text: string) => text;
const broken = { now: true };
function Panel() {
  if (broken.now) throw new TypeError("rows is undefined");
  return createElement("p", null, "nội dung panel");
}

test("panel lỗi chỉ thay phần của nó, nêu nguyên nhân và thử lại được", async () => {
  broken.now = true;
  const { host } = mount(createElement("div", null, createElement("nav", null, "thanh bên"), createElement(RenderBoundary, { area: "Files", hide: plain }, createElement(Panel, null))));
  await settled();
  assert.match(host.textContent, /thanh bên/);
  assert.match(host.textContent, /Không hiện được Files/);
  assert.match(host.textContent, /TypeError: rows is undefined/);
  broken.now = false;
  flushSync(() => page.click(host.find("button", "Thử lại")));
  assert.match(host.textContent, /thanh bênnội dung panel/);
});

test("đổi sang tab khác thì thông báo lỗi của tab cũ không còn", async () => {
  broken.now = true;
  const view = (key: string, child: unknown) => createElement(RenderBoundary, { area: key, resetKey: key, hide: plain }, child);
  const { host, render } = mount(view("a", createElement(Panel, null)));
  await settled();
  render(view("b", createElement("p", null, "tab khác")));
  assert.equal(host.textContent, "tab khác");
});

test("hộp thoại lỗi đóng được", async () => {
  broken.now = true;
  let closed = 0;
  const { host } = mount(createElement(RenderBoundary, { area: "Git", hide: plain, onClose: () => (closed += 1) }, createElement(Panel, null)));
  page.click(host.find("button", "Đóng"));
  assert.equal(closed, 1);
});

test("lỗi ngoài mọi panel hiện toàn cửa sổ, báo agent vẫn chạy và nạp lại được", async () => {
  broken.now = true;
  let reloads = 0;
  const { host } = mount(createElement(WindowBoundary, { theme: "dark", hide: plain, onReload: () => (reloads += 1) }, createElement(Panel, null)));
  await settled();
  assert.match(host.textContent, /Không hiện được FLOW.*rows is undefined.*Agent đang chạy không bị dừng/);
  page.click(host.find("button", "Nạp lại cửa sổ"));
  assert.equal(reloads, 1);
});

test("nguyên nhân chỉ hiện sau khi đã che secret; không che được thì nói rõ là đang giấu", async () => {
  broken.now = true;
  const asked: string[] = [];
  const answers = [async (text: string) => (asked.push(text), "[redacted]"), async () => { throw new Error("no core"); }];
  const [hidden, unchecked] = answers.map((hide) => mount(createElement(RenderBoundary, { area: "Diff", hide }, createElement(Panel, null))).host);
  assert.doesNotMatch(hidden!.textContent, /rows is undefined/);
  await settled();
  assert.deepEqual(asked, ["TypeError: rows is undefined"]);
  assert.match(hidden!.textContent, /\[redacted\]/);
  assert.doesNotMatch(unchecked!.textContent, /rows is undefined/);
  assert.match(unchecked!.textContent, /chưa kiểm tra được có secret hay không/);
});

for (const [entry, screen, name] of [["main.tsx", "App", "cửa sổ chính"], ["resources.tsx", "ResourcePanel", "bảng tài nguyên"]] as const) {
  test(`${name} bọc toàn màn: màn hỏng vẫn có nguyên nhân đã qua lõi và nút nạp lại`, async () => {
    const asked: unknown[] = [];
    const host = page.createElement("div");
    Object.assign(page, { getElementById: () => host });
    Object.assign(globalThis, {
      location: { search: "?language=en&theme=dark" },
      __TAURI__: { core: { invoke: async (command: string, input: { text: string }) => (asked.push([command, input]), `checked ${input.text}`) } },
    });
    const bundle = await build({
      entryPoints: [fileURLToPath(new URL(`../${entry}`, import.meta.url))],
      bundle: true,
      write: false,
      format: "esm",
      jsx: "automatic",
      define: { "process.env.NODE_ENV": '"production"' },
      plugins: [{
        name: "broken-screen",
        setup: (builder) => {
          builder.onLoad({ filter: /\.css$/ }, () => ({ contents: "", loader: "js" }));
          builder.onLoad({ filter: new RegExp(`/${screen}\\.tsx$`) }, () => ({ contents: `export function ${screen}() { throw new Error("no rows"); }`, loader: "js" }));
        },
      }],
    });
    await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0]!.contents).toString("base64")}`);
    await settled();
    await settled();
    assert.deepEqual(asked, [["hide_secrets", { text: "Error: no rows" }]]);
    assert.match(host.textContent, /FLOW could not be shown.*checked Error: no rows.*Running agents are not stopped/);
    assert.ok(host.find("button", "Reload window"));
  });
}
