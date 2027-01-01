import assert from "node:assert/strict";
import { test } from "node:test";
import { versionProblem } from "../nodeVersion.mjs";

test("Node cũ hơn mức cần thì nêu cả hai phiên bản", () => {
  assert.equal(versionProblem(">=24.0.0", "22.20.1"), "FLOW needs Node.js 24.0.0 or later, but this is 22.20.1");
  assert.equal(versionProblem(">=24.10.0", "24.9.3"), "FLOW needs Node.js 24.10.0 or later, but this is 24.9.3");
});

test("đúng mức hoặc mới hơn thì chạy, không đọc được mức cần thì báo", () => {
  for (const running of ["24.0.0", "24.24.0", "26.1.0"]) assert.equal(versionProblem(">=24.0.0", running), undefined);
  assert.match(versionProblem("latest", "24.0.0")!, /cannot read/);
});
