import assert from "node:assert/strict";
import { test } from "node:test";
import type { ConfiguredAgent } from "./core.ts";
import { agentChange, argumentGroups, argumentNotes, readableArgument, splitArguments, splitVariables, withoutGroup } from "./agentArguments.ts";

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
  assert.deepEqual(argumentNotes({ desk_sandbox: null, dropped_arguments: [] }), []);
  assert.deepEqual(argumentNotes({ desk_sandbox: "--sandbox danger-full-access", dropped_arguments: [] }), ["Sandbox do Desk giữ"]);
  assert.deepEqual(argumentNotes({ desk_sandbox: "--sandbox danger-full-access", dropped_arguments: ["-s read-only"] }), ["Sandbox do Desk giữ", "Bỏ qua -s read-only"]);
});
