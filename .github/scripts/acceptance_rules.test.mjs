import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { assess, GATES, parseMatrix, testListings, testTargets } from "./acceptance_rules.mjs";

const SHA = "a".repeat(40);
const MATRIX = `# X
| Mã | Phạm vi | Bất biến | Nguồn | Chủ | Bằng chứng | Giới hạn |
|---|---|---|---|---|---|---|
| A-1 | Hệ thống | Một | REQ-001 | \`src/a.rs\` | \`tests/docs.rs\` | Không |
| A-2 | Desk | Hai | REQ-002 | \`desk/src/a.rs\` | \`ui-tests\`, \`attested:packaged-app\` | Chưa thử Linux |
`;
const local = (change = {}) => ({
  kind: "local",
  sha: SHA,
  clean: true,
  platform: { os: "macOS", release: "27.3", arch: "arm64" },
  gates: GATES.map(({ id }) => ({ id, exit: 0 })),
  tests: [{ target: "tests/docs.rs", passed: 21, failed: 0, ignored: 0 }],
  ...change,
});
const github = (change = {}) => ({
  kind: "github",
  sha: SHA,
  jobs: [{ name: "check (ubuntu-latest)", conclusion: "success" }, { name: "desk", conclusion: "success" }],
  openHighPriority: [],
  ...change,
});
const attested = (change = {}) => ({
  kind: "attested",
  sha: SHA,
  attestations: [{ id: "packaged-app", result: "pass", by: "maintainer", at: "2027-01-02", evidence: "https://example.com/run", ...change }],
});
const judge = (records, options) => assess(parseMatrix(MATRIX), records, SHA, options);
const full = (change = {}) => [change.local ?? local(), change.github ?? github(), change.attested ?? attested()];

test("đủ bằng chứng cùng một bản thì đạt, và phân biệt máy kiểm với người xác nhận", () => {
  const card = judge(full());
  assert.equal(card.accepted, true);
  assert.deepEqual(card.rows[1].evidence.map(({ kind }) => kind), ["machine", "attested"]);
  assert.equal(card.rows[1].limits, "Chưa thử Linux");
});

test("bản ghi của commit khác bị loại và nêu tên, không được tính", () => {
  const other = "b".repeat(40);
  const card = judge(full({ local: local({ sha: other }) }));
  assert.equal(card.accepted, false);
  assert.match(card.rejected[0], new RegExp(other));
  assert.equal(card.rows[0].status, "missing");
  assert.equal(judge([...full(), local({ sha: other })]).accepted, false);
});

test("thiếu bất kỳ bản ghi nào thì không đạt", () => {
  for (const skipped of [0, 1, 2]) assert.equal(judge(full().filter((_, index) => index !== skipped)).accepted, false, `${skipped}`);
  assert.equal(judge([]).accepted, false);
});

test("lệnh đỏ, test lỗi hoặc không có ca nào chạy thì không đạt", () => {
  const gates = GATES.map(({ id }) => ({ id, exit: id === "clippy" ? 101 : 0 }));
  assert.equal(judge(full({ local: local({ gates }) })).accepted, false);
  const result = (change) => judge(full({ local: local({ tests: [{ target: "tests/docs.rs", passed: 21, failed: 0, ignored: 0, ...change }] }) })).rows[0].status;
  assert.equal(result({ failed: 1 }), "failed");
  assert.equal(result({ passed: 0, ignored: 3 }), "missing");
});

test("chạy lại thấy xanh không che được lượt đỏ trước đó", () => {
  const red = local({ tests: [{ target: "tests/docs.rs", passed: 20, failed: 1, ignored: 0 }] });
  const card = judge([red, ...full()]);
  assert.equal(card.rows[0].status, "failed");
  assert.equal(card.accepted, false);
});

test("lượt chạy thiếu phần Mac, trên cây còn sửa dở hoặc trên Linux không thay được lượt Mac đầy đủ", () => {
  const partial = local({ gates: GATES.slice(0, 3).map(({ id }) => ({ id, exit: 0 })) });
  const card = judge(full({ local: partial }));
  assert.equal(card.accepted, false);
  assert.ok(card.gates.some(({ id, status }) => id === "rust-tests-desk" && status === "missing"));
  assert.equal(judge(full({ local: local({ clean: false }) })).accepted, false);
  assert.equal(judge(full({ local: local({ platform: { os: "Linux" } }) })).accepted, false);
});

test("job macOS trên GitHub chỉ để tham khảo nhưng luôn được nêu, còn Ubuntu bắt buộc xanh", () => {
  const jobs = (ubuntu, desk) => github({ jobs: [{ name: "check (ubuntu-latest)", conclusion: ubuntu }, ...(desk ? [{ name: "desk", conclusion: desk }] : [])] });
  const cancelled = judge(full({ github: jobs("success", "cancelled") }));
  assert.equal(cancelled.accepted, true);
  assert.equal(cancelled.hostedMac, "cancelled");
  assert.equal(judge(full({ github: jobs("success") })).hostedMac, "missing");
  assert.equal(judge(full({ github: jobs("failure", "success") })).accepted, false);
  assert.equal(judge(full({ github: jobs(null, "success") })).accepted, false);
});

test("còn issue ưu tiên cao thì chưa đạt, trừ chính issue nghiệm thu", () => {
  const open = github({ openHighPriority: [366, 367] });
  assert.deepEqual(judge(full({ github: open }), { acceptanceIssue: 367 }).unresolved, [366]);
  assert.equal(judge(full({ github: open }), { acceptanceIssue: 367 }).accepted, false);
  assert.equal(judge(full({ github: github({ openHighPriority: [367] }) }), { acceptanceIssue: 367 }).accepted, true);
});

test("người xác nhận phải nêu tên, ngày và bằng chứng; chưa chạy thì vẫn là chưa đủ", () => {
  for (const change of [{ by: "" }, { at: "" }, { evidence: "" }, { result: "incomplete" }, { result: "ok" }]) {
    assert.equal(judge(full({ attested: attested(change) })).rows[1].status, "missing", JSON.stringify(change));
  }
  assert.equal(judge(full({ attested: attested({ result: "fail" }) })).rows[1].status, "failed");
});

test("ma trận rỗng, trùng mã, thiếu cột hoặc không có bằng chứng thì báo lỗi", () => {
  for (const broken of ["# X", MATRIX.replace("A-2", "A-1"), MATRIX.replace(" | Không |", " |"), MATRIX.replace("`tests/docs.rs`", "đạt")]) {
    assert.throws(() => parseMatrix(broken), undefined, broken);
  }
  assert.throws(() => assess(parseMatrix(MATRIX), [], "abc1234"), /full commit/);
});

test("đọc số ca theo đúng tệp test, kể cả khi hai crate trùng tên tệp", () => {
  const targets = new Map([["/r/target/one", "tests/ask.rs"], ["/r/target/two", "desk/tests/ask.rs"]]);
  const log = [
    "     Running tests/ask.rs (target/one)",
    "test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.1s",
    "     Running tests/ask.rs (target/two)",
    "test result: FAILED. 4 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s",
    "   Doc-tests flow_local",
    "test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s",
  ].join("\n");
  assert.deepEqual(testTargets(log, targets, "/r"), [
    { target: "tests/ask.rs", passed: 3, failed: 0, ignored: 1 },
    { target: "desk/tests/ask.rs", passed: 4, failed: 2, ignored: 0 },
  ]);
  assert.throws(() => testTargets("     Running tests/x.rs (target/three)", targets, "/r"), /three/);
});

test("ma trận thật đọc được, tệp nêu trong đó đều có và mọi phép kiểm đều được biết", () => {
  const rows = parseMatrix(readFileSync("docs/architecture/acceptance.md", "utf8"));
  const gates = new Set(GATES.map(({ id }) => id));
  assert.deepEqual(new Set(rows.map(({ scope }) => scope)), new Set(["Hệ thống", "Desk"]));
  for (const { id, evidence, owners } of rows) {
    for (const item of evidence) assert.ok(gates.has(item) || item.startsWith("attested:") || existsSync(item), `${id}: ${item}`);
    for (const owner of owners) assert.ok(existsSync(owner), `${id}: ${owner}`);
  }
});

test("công cụ chạy mọi lệnh bắt buộc trong AGENTS.md", () => {
  const block = /```sh\n(cd ui && npm ci[\s\S]*?)```/.exec(readFileSync("AGENTS.md", "utf8"))[1];
  const required = block.split(/\n| && /).filter((line) => line && !line.startsWith("cd ") && !line.startsWith("cargo test"));
  const covered = GATES.map(({ command }) => (command[0] === "sh" ? command.at(-1) : command.join(" ")));
  assert.ok(required.length >= 8, `${required}`);
  assert.deepEqual(required.filter((line) => !covered.includes(line)), []);
});

test("tên tệp test tra theo đúng nhóm crate mà phép kiểm đã dựng", () => {
  const ran = GATES.filter(({ id }) => id.startsWith("rust-tests-")).map(({ command }) => command.slice(1));
  const listed = testListings();
  assert.equal(listed.length, ran.length);
  ran.forEach((args, index) => assert.deepEqual(listed[index], [...args, "--no-run", "--message-format=json"]));
});
