import assert from "node:assert/strict";
import { test } from "node:test";
import type { ConfiguredAgent } from "./core.ts";
import { agentChange, argumentGroups, argumentNotes, environmentNotes, expireAccount, modelChoices, modelNotes, readableArgument, splitArguments, splitVariables, withoutGroup } from "./agentArguments.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

test("tham số gõ vào tách theo cách của shell nhưng không thay biến hay chạy lệnh", () => {
  assert.deepEqual(splitArguments(`--add-dir "/a b" 'c d' e\\ f "" --x="1 2"`), { words: ["--add-dir", "/a b", "c d", "e f", "", "--x=1 2"] });
  assert.deepEqual(splitArguments("$HOME `id` $(id) a|b ~"), { words: ["$HOME", "`id`", "$(id)", "a|b", "~"] });
  assert.deepEqual(splitArguments('"a\\"b" "c\\d"'), { words: ['a"b', "c\\d"] });
  assert.deepEqual(splitArguments("  \n "), { words: [] });
});

test("dấu nháy chưa đóng hoặc chữ bị sửa tự động thì báo, không đoán", () => {
  assert.match(splitArguments('--name "a').problem!, /nháy/);
  assert.match(splitArguments("--name 'a").problem!, /nháy/);
  assert.match(splitArguments("a\\").problem!, /\\/);
  assert.match(splitArguments("—yolo").problem!, /gạch/);
  assert.match(splitArguments("--name “a b”").problem!, /nháy/);
  assert.deepEqual(splitArguments("'a — “b”'"), { words: ["a — “b”"] });
});

test("mỗi chip gồm một cờ và giá trị theo sau, xoá chip chỉ xoá đúng phần đó", () => {
  const words = ["--verbose", "--add-dir", "/a", "/b", "-c", "x=1", "--", "--literal", "z"];
  const groups = argumentGroups(words);
  assert.deepEqual(groups.map(({ text }) => text), ["--verbose", "--add-dir /a", "/b", "-c x=1", "--", "--literal", "z"]);
  assert.deepEqual(withoutGroup(words, groups[1]!), ["--verbose", "/b", "-c", "x=1", "--", "--literal", "z"]);
  assert.deepEqual(withoutGroup(words, groups[5]!), ["--verbose", "--add-dir", "/a", "/b", "-c", "x=1", "--", "z"]);
});

test("tham số hiện ra không giấu được khoảng trắng hay ký tự ẩn", () => {
  assert.equal(readableArgument("--x=1"), "--x=1");
  assert.equal(readableArgument("a b"), "'a b'");
  assert.equal(readableArgument(""), "''");
  assert.equal(readableArgument("a\u202eb\n\u200b"), "'a\\u{202e}b\\u{a}\\u{200b}'");
});

test("biến môi trường đọc theo dạng KEY=VALUE, giữ nguyên dấu gạch chéo ngược", () => {
  assert.deepEqual(splitVariables(`A=1 B="x y" C=C:\\tmp D= E=a=b`), {
    variables: [
      { name: "A", value: "1" },
      { name: "B", value: "x y" },
      { name: "C", value: "C:\\tmp" },
      { name: "D", value: "" },
      { name: "E", value: "a=b" },
    ],
  });
  for (const text of ["A", "=1", "1A=2", "A-B=1", "A=1 lạc"]) assert.match(splitVariables(text).problem!, /KEY=VALUE/);
  assert.ok(!splitVariables("SECRET hunter2").problem!.includes("hunter2"));
  assert.match(splitVariables('A="1').problem!, /nháy/);
});

test("sửa một mục thì gửi cả cấu hình hiện có, biến môi trường chỉ gửi tên", () => {
  const agent = { name: "claude", program: "claude", model: "opus", effort: null, permission: null, arguments: ["--verbose"], environment: ["TOKEN"] } as unknown as ConfiguredAgent;
  assert.deepEqual(agentChange(agent, { effort: "high" }), {
    kind: "agent",
    name: "claude",
    program: "claude",
    model: "opus",
    effort: "high",
    permission: null,
    arguments: ["--verbose"],
    environment: [{ name: "TOKEN", value: null }],
  });
});

test("Codex ghi rõ sandbox do Desk giữ và nêu tham số bị bỏ qua", () => {
  const none = { ignored_project_files: [] };
  assert.deepEqual(argumentNotes({ ...none, desk_sandbox: null, dropped_arguments: [] }), []);
  assert.deepEqual(argumentNotes({ ...none, desk_sandbox: "--sandbox danger-full-access", dropped_arguments: [] }), ["Sandbox do Desk giữ"]);
  assert.deepEqual(argumentNotes({ ...none, desk_sandbox: "--sandbox danger-full-access", dropped_arguments: ["-s read-only"] }), ["Sandbox do Desk giữ", "Bỏ qua -s read-only"]);
});

test("opencode nêu tên server bị loại, cấu hình repo không đọc và biến bị Desk thay", () => {
  const agent = { desk_sandbox: "--standalone", dropped_arguments: ["--server http://127.0.0.1:1"], ignored_project_files: ["opencode.json", ".opencode"] };
  assert.deepEqual(argumentNotes(agent), ["Sandbox do Desk giữ", "Bỏ qua --server http://127.0.0.1:1", "Không đọc opencode.json, .opencode của repo"]);
  assert.deepEqual(environmentNotes({ replaced_environment: [] }), []);
  assert.deepEqual(environmentNotes({ replaced_environment: ["OPENCODE_CONFIG_CONTENT"] }), ["Desk thay OPENCODE_CONFIG_CONTENT"]);
});

test("chỉ agent dùng model tại máy ghi rõ không gửi mã ra ngoài", () => {
  assert.deepEqual(modelNotes({ family: "opencode" }), ["Model chạy tại máy, không gửi mã ra ngoài"]);
  for (const family of ["claude", "codex", null] as const) assert.deepEqual(modelNotes({ family }), []);
});

test("đổi model bỏ effort không hỗ trợ và trả tốc độ nhanh về mặc định", () => {
  const agent = { family: "codex", arguments: [], environment: [], model: "a", effort: "high", speed: "fast",
    choices: { efforts: ["low", "high"], model_options: [{ id: "b", efforts: ["low"] }] } } as unknown as ConfiguredAgent;
  assert.deepEqual(agentChange(agent, { model: "b" }), { ...agentChange(agent, {}), model: "b", effort: null, speed: "inherit" });
  assert.deepEqual(agentChange({ ...agent, effort: "low" }, { model: "b" }), { ...agentChange(agent, {}), model: "b", effort: "low", speed: "inherit" });
});

test("chỉ cho chọn Nhanh theo bằng chứng của đúng hãng và đúng model", () => {
  const agent = { family: "codex", model: "a", choices: { efforts: ["low"], model_options: [
    { id: "a", service_tiers: ["priority"], efforts: [] }, { id: "b", fast_mode: true, efforts: null },
  ] } } as unknown as ConfiguredAgent;
  assert.deepEqual(modelChoices(agent), { efforts: [], fast: true });
  assert.deepEqual(modelChoices(agent, "b"), { efforts: ["low"], fast: false });
  assert.equal(modelChoices({ ...agent, family: "claude" }, "b").fast, true);
  assert.equal(modelChoices({ ...agent, family: "claude" }).fast, false);
  assert.equal(modelChoices(agent, "unknown").fast, false);
  assert.deepEqual(modelChoices({ ...agent, set_by_arguments: ["model"] }), { efforts: ["low"], fast: false });
});

test("tách trạng thái đăng nhập khỏi danh mục và quyền dùng model", () => {
  const agent = { family: "claude", account: { state: "signed_in", plan: "pro" }, model_listing: "listed" } as const;
  assert.deepEqual(modelNotes(agent), ["Đã đăng nhập · Pro · Có trong danh mục"]);
  assert.deepEqual(modelNotes({ ...agent, account: { state: "signed_out", plan: null }, model_listing: null }), ["Chưa đăng nhập"]);
  assert.deepEqual(modelNotes({ family: "codex", account: { state: "unavailable", plan: null }, model_listing: "not_listed" }), ["Chưa xác định tài khoản · Không có trong danh mục"]);
});

test("hết 15 phút bỏ tài khoản và trạng thái model, giữ lần làm mới sau", () => {
  const agent = { model_catalog_refreshed_at_ms: 1000, account: { state: "signed_in", plan: "pro" }, model_listing: "listed" } as ConfiguredAgent;
  assert.equal(expireAccount(agent, 900999), agent);
  const expired = expireAccount(agent, 901000);
  assert.equal(expired.account, null);
  assert.equal(expired.model_listing, null);
  assert.equal(expireAccount(expired, 902000), expired);
  const fresh = { ...agent, model_catalog_refreshed_at_ms: 901000 };
  assert.equal(expireAccount(fresh, 902000), fresh);
});
