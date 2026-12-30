import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { missingProof, pullGap } from "./issue_closure.mjs";

const comment = (body, extra = {}) => ({
  body,
  authorAssociation: "OWNER",
  createdAt: "2027-01-02T00:00:00Z",
  ...extra,
});

const pull = (body, extra = {}) => ({
  body,
  merged: true,
  mergedAt: "2027-01-02T00:00:00Z",
  ...extra,
});

const issue = (extra = {}) => ({
  body: "",
  stateReason: "COMPLETED",
  duplicateOf: null,
  reopenedAt: null,
  withdrawnByReporter: false,
  comments: [],
  pulls: [],
  ...extra,
});

test("đóng là đã xong mà không có minh chứng thì bị từ chối", () => {
  assert.match(missingProof(issue()), /Evidence:/);
});

test("PR đã merge có mục kiểm thì đủ minh chứng", () => {
  for (const heading of ["Verification", "Kiểm tra", "Kiểm", "Đã kiểm"]) {
    const body = `## Problem\n\nX\n\n## ${heading}\n\n\`cargo test\` passes on macOS.\n\n## Risk\n`;
    assert.equal(missingProof(issue({ pulls: [pull(body)] })), null, heading);
  }
});

test("PR chưa merge hoặc để nguyên mục kiểm của mẫu thì chưa đủ", () => {
  const template = readFileSync(new URL("../pull_request_template.md", import.meta.url), "utf8");
  assert.match(template, /^## Verification$/m);
  assert.ok(missingProof(issue({ pulls: [pull(template.replaceAll("\n", "\r\n"))] })));
  assert.ok(missingProof(issue({ pulls: [pull(template)] })));
  assert.ok(missingProof(issue({ pulls: [pull("## Problem\n\nX")] })));
  assert.ok(missingProof(issue({ pulls: [pull(null)] })));
  assert.ok(
    missingProof(issue({ pulls: [pull("## Verification\n\nRan it", { merged: false })] })),
  );
});

test("bình luận Evidence phải dẫn tới thứ kiểm lại được", () => {
  const accepted = [
    "Evidence: fixed by #12",
    "Evidence:\nhttps://github.com/baodhg/FLOW/actions/runs/1",
    "Evidence: commit 77e48477",
    "Evidence:\n```\ncargo test --locked\nok\n```",
  ];
  for (const body of accepted) {
    assert.equal(missingProof(issue({ comments: [comment(body)] })), null, body);
  }
  for (const body of ["Evidence:", "Evidence: it works now", "Fixed in #12"]) {
    assert.ok(missingProof(issue({ comments: [comment(body)] })), body);
  }
});

test("minh chứng của người không giữ repo không được tính", () => {
  const outsider = comment("Evidence: #12", { authorAssociation: "NONE" });
  assert.ok(missingProof(issue({ comments: [outsider] })));
});

test("minh chứng có trước lần mở lại gần nhất không còn được tính", () => {
  const reopenedAt = "2027-01-03T00:00:00Z";
  assert.ok(missingProof(issue({ reopenedAt, comments: [comment("Evidence: #12")] })));
  assert.ok(missingProof(issue({ reopenedAt, pulls: [pull("## Kiểm\n\nĐã chạy test")] })));
  const fresh = comment("Evidence: #13", { createdAt: "2027-01-04T00:00:00Z" });
  assert.equal(missingProof(issue({ reopenedAt, comments: [fresh] })), null);
});

test("không làm thì phải có lý do", () => {
  const closed = { stateReason: "NOT_PLANNED" };
  assert.match(missingProof(issue(closed)), /Reason:/);
  assert.ok(missingProof(issue({ ...closed, comments: [comment("Reason:")] })));
  const reason = comment("Reason: ADR-0003 keeps keyword search first.");
  assert.equal(missingProof(issue({ ...closed, comments: [reason] })), null);
});

test("người báo từ bên ngoài được tự rút issue nhưng không tự nhận là đã xong", () => {
  const withdrawn = { withdrawnByReporter: true };
  assert.equal(missingProof(issue({ ...withdrawn, stateReason: "NOT_PLANNED" })), null);
  assert.ok(missingProof(issue(withdrawn)));
});

test("đóng vì trùng thì phải trỏ tới issue gốc", () => {
  const closed = { stateReason: "DUPLICATE" };
  assert.match(missingProof(issue(closed)), /original/);
  assert.equal(missingProof(issue({ ...closed, duplicateOf: 7 })), null);
});

test("lý do đóng lạ thì báo lỗi thay vì cho qua", () => {
  assert.throws(() => missingProof(issue({ stateReason: "OTHER" })), /OTHER/);
});

const CRITERIA = "### Done when\n\n- [ ] AC-1 A\n      Check: x\n- [ ] AC-2 (failure case) B\n      Check: y";

test("minh chứng phải nhắc tới từng tiêu chí của issue", () => {
  const body = CRITERIA;
  const half = missingProof(issue({ body, comments: [comment("Evidence:\n- AC-1: #12")] }));
  assert.match(half, /AC-2/);
  assert.doesNotMatch(half, /AC-1\b/);
  const full = comment("Evidence:\n- AC-1: #12\n- AC-2: `cargo test`");
  assert.equal(missingProof(issue({ body, comments: [full] })), null);
  const split = [comment("Evidence: AC-1 in #12"), comment("Evidence: AC-2 in #13")];
  assert.equal(missingProof(issue({ body, comments: split })), null);
});

test("PR đóng issue mà thiếu mục kiểm hoặc sót tiêu chí thì bị chặn trước khi merge", () => {
  const closes = [{ number: 12, body: CRITERIA }];
  assert.equal(pullGap({ body: "", closes: [] }), null);
  assert.match(pullGap({ body: "## Problem\n\nX", closes }), /Verification/);
  assert.match(pullGap({ body: "## Kiểm tra\n\nAC-1 `cargo test`", closes }), /#12.*AC-2/);
  assert.equal(pullGap({ body: "## Verification\n\nAC-1 and AC-2: tests pass", closes }), null);
});

test("AC-1 không được tính là đã nhắc khi chỉ có AC-10", () => {
  const closes = [{ number: 12, body: "### Done when\n\n- [ ] AC-1 A\n      Check: x" }];
  assert.ok(pullGap({ body: "## Verification\n\nAC-10 passes", closes }));
});
