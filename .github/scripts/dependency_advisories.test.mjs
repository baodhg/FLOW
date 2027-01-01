import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { check, packagesIn } from "./dependency_advisories.mjs";

const CARGO = `version = 4

[[package]]
name = "flow-local"
version = "0.1.0"

[[package]]
name = "old-parser"
version = "1.2.3"
source = "registry+https://github.com/rust-lang/crates.io-index"
`;
const NPM = JSON.stringify({ packages: { "": { name: "flow-ui" }, "node_modules/a/node_modules/@scope/b": { version: "2.0.0" }, "node_modules/own": { link: true } } });
const LOCKS = [{ path: "Cargo.lock", text: CARGO }, { path: "ui/package-lock.json", text: NPM }];
const ACCEPTED = { id: "RUSTSEC-2026-0001", package: "old-parser", reason: "not compiled", review_by: "2027-04-01" };

function service(byPackage, details = {}) {
  return async (url, { body }) => {
    const json = async () => {
      if (!body) return details[decodeURIComponent(url.split("/").at(-1))] ?? {};
      return { results: JSON.parse(body).queries.map((query) => byPackage(query)) };
    };
    return { ok: true, status: 200, json };
  };
}

const vulnerable = service(({ package: { name } }) => (name === "old-parser" ? { vulns: [{ id: "GHSA-1" }] } : {}), {
  "GHSA-1": { aliases: ["RUSTSEC-2026-0001"], summary: "reads past the end" },
});
const run = (fetcher, accepted = [], today = "2027-01-01", locks = LOCKS) => check({ locks, accepted, today, fetcher });

test("đọc được hai tệp khoá thật và bỏ gói của chính FLOW", () => {
  for (const path of ["Cargo.lock", "ui/package-lock.json"]) {
    const packages = packagesIn(path, readFileSync(new URL(`../../${path}`, import.meta.url), "utf8"));
    assert.ok(packages.length > 20, `${path}: ${packages.length}`);
    assert.ok(!packages.some(({ name }) => name.startsWith("flow-")));
  }
  assert.deepEqual(packagesIn("ui/package-lock.json", NPM), [{ ecosystem: "npm", name: "@scope/b", version: "2.0.0" }]);
});

test("gói có lỗ hổng thì hỏng, nêu tên gói, phiên bản và mã cảnh báo", async () => {
  const { code, lines } = await run(vulnerable);
  assert.equal(code, 1);
  assert.equal(lines[0], "old-parser 1.2.3 has GHSA-1: reads past the end");
});

test("cảnh báo đã chấp nhận vẫn được in, khớp cả mã khác của cùng cảnh báo", async () => {
  const { code, lines } = await run(vulnerable, [ACCEPTED]);
  assert.equal(code, 0);
  assert.match(lines[0], /^accepted until 2027-04-01: old-parser RUSTSEC-2026-0001, not compiled$/);
});

test("quá ngày xem lại, thiếu lý do, khác gói hoặc không còn cảnh báo thì hỏng", async () => {
  assert.match((await run(vulnerable, [ACCEPTED], "2027-04-02")).lines[0], /look at it again/);
  assert.match((await run(vulnerable, [{ ...ACCEPTED, reason: "" }])).lines[0], /needs id, package, reason and review_by/);
  assert.match((await run(vulnerable, [{ ...ACCEPTED, package: "other" }])).lines[0], /^old-parser 1\.2\.3 has GHSA-1/);
  const gone = await run(service(() => ({})), [ACCEPTED]);
  assert.equal(gone.code, 1);
  assert.match(gone.lines[0], /no longer reported/);
});

test("trang kết quả tiếp theo cũng được đọc", async () => {
  const paged = service(({ package: { name }, page_token: page }) => {
    if (name !== "old-parser") return {};
    return page ? { vulns: [{ id: "GHSA-2" }] } : { vulns: [{ id: "GHSA-1" }], next_page_token: "more" };
  });
  const { lines } = await run(paged);
  assert.match(lines[0], /GHSA-1/);
  assert.match(lines[1], /GHSA-2/);
});

test("dịch vụ hỏng, trả thiếu hoặc tệp khoá không đọc được thì là chưa kiểm, không phải sạch", async () => {
  const offline = async () => { throw new TypeError("fetch failed", { cause: new Error("getaddrinfo ENOTFOUND api.osv.dev") }); };
  const refused = async () => ({ ok: false, status: 503 });
  const short = async () => ({ ok: true, json: async () => ({ results: [] }) });
  for (const [fetcher, reason] of [[offline, /ENOTFOUND/], [refused, /answered 503/], [short, /got 0 answers/]]) {
    const { code, lines } = await run(fetcher);
    assert.equal(code, 2);
    assert.equal(lines.length, 1);
    assert.match(lines[0], /^not checked: /);
    assert.match(lines[0], reason);
  }
  const unreadable = await run(vulnerable, [], "2027-01-01", [{ path: "Cargo.lock", text: "" }]);
  assert.deepEqual(unreadable, { code: 2, lines: ["not checked: cannot read the packages in Cargo.lock"] });
});
