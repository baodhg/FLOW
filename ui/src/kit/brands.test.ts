import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";
import { BRANDS, brandOf } from "./brands.ts";

interface AgentLook {
  family: string | null | undefined;
  size?: number;
}

const { outputFiles } = buildSync({
  stdin: {
    contents: `
      import { createElement } from "react";
      import { renderToStaticMarkup } from "react-dom/server.edge";
      import { AgentBrandIcon } from "./BrandIcon";
      export const draw = (look) => renderToStaticMarkup(createElement(AgentBrandIcon, look));
    `,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  define: { "process.env.NODE_ENV": '"production"' },
});
const { draw } = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as { draw: (look: AgentLook) => string };

const claude = brandOf("claude")!;
const codex = brandOf("codex")!;

test("kho có Claude và Codex, mỗi mã một mục", () => {
  const ids = BRANDS.map(({ id }) => id);
  assert.equal(new Set(ids).size, ids.length);
  assert.equal(claude.name, "Claude");
  assert.equal(codex.name, "OpenAI");
});

test("mỗi hãng có hình, nguồn, giấy phép và chủ thương hiệu", () => {
  for (const { id, name, path, viewBox, source, license, trademark } of BRANDS) {
    for (const text of [name, path, source, license, trademark]) assert.notEqual(text.trim(), "", id);
    assert.match(viewBox, /^-?[\d.]+ -?[\d.]+ [\d.]+ [\d.]+$/, id);
  }
});

test("kho logo không có địa chỉ mạng nào", () => {
  assert.doesNotMatch(JSON.stringify(BRANDS), /https?:|\/\/|url\(|data:/i);
});

test("mỗi agent vẽ đúng logo của hãng", () => {
  assert.ok(draw({ family: "claude" }).includes(claude.path));
  assert.ok(draw({ family: "codex" }).includes(codex.path));
  assert.ok(draw({ family: "agy" }).includes(brandOf("agy")!.path));
});

test("agent chưa rõ hoặc mã lạ thì vẽ cùng một hình trung tính, không phải logo hãng nào", () => {
  const neutral = draw({ family: null });
  assert.match(neutral, /^<svg/);
  for (const family of [undefined, "", "Claude", "gemini", "constructor", "__proto__"]) assert.equal(draw({ family }), neutral);
  for (const { path } of BRANDS) assert.ok(!neutral.includes(path));
});

test("agent chạy model tại máy dùng hình máy, không phải logo hãng hay hình trung tính", () => {
  const machine = draw({ family: "opencode", size: 12 });
  assert.match(machine, /<rect x="5" y="5" width="10" height="10"/);
  assert.match(machine, /width:12px;height:12px/);
  assert.equal(brandOf("opencode"), undefined);
});

test("logo mặc định giữ màu hãng với Claude cam và OpenAI đen hoặc trắng", () => {
  assert.match(draw({ family: "claude" }), /color:#D97757/i);
  assert.match(draw({ family: "codex" }), /color:var\(--fl-logo-mono\)/);
  const tokens = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");
  const light = tokens.slice(0, tokens.indexOf('[data-theme="dark"]'));
  const dark = tokens.slice(tokens.indexOf('[data-theme="dark"]'));
  assert.match(light, /--fl-logo-mono: #000000;/);
  assert.match(dark, /--fl-logo-mono: #ffffff;/);
});

test("logo hãng dùng lớp riêng, không trùng lớp logo FLOW ở thanh bên", () => {
  for (const family of ["claude", "codex"]) {
    assert.match(draw({ family }), /class="fl-icon fl-logo"/);
    assert.doesNotMatch(draw({ family }), /fl-brand/);
  }
});

test("cỡ truyền vào áp cho cả logo và hình trung tính", () => {
  for (const family of ["claude", "codex", null]) assert.match(draw({ family, size: 12 }), /width:12px;height:12px/);
});

test("nút chính cho logo đơn sắc cùng màu chữ và giữ màu riêng của Claude", () => {
  const kit = readFileSync(new URL("./kit.css", import.meta.url), "utf8");
  const primary = kit.match(/\.fl-root \.fl-button-primary\s*\{([^}]*)\}/)?.[1] ?? "";
  assert.match(primary, /--fl-logo-mono:\s*currentColor;/);
  assert.match(draw({ family: "codex" }), /color:var\(--fl-logo-mono\)/);
  assert.match(draw({ family: "claude" }), /color:#D97757/i);
});
