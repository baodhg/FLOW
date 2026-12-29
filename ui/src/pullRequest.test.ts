import assert from "node:assert/strict";
import { test } from "node:test";
import type { Check, PullRequest, PullRequests } from "./core.ts";
import { byWorkflow, checkProgress, createBlocker, draftOf, mergeBlocker, mergeWarnings, phaseOf, secondsOf, sortChecks } from "./pullRequest.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const check = (name: string, state: Check["state"]): Check => ({ name, workflow: null, state, started_at: "2026-12-28T10:00:00Z", completed_at: "2026-12-28T10:01:05Z", page: null, steps: [], steps_omitted: 0 });
const pull: PullRequest = {
  number: 1, title: "", description: { author: "an", is_bot: false, written_at: null, text: "" }, state: "open", is_draft: false, base: "main", head: "abc", merge_state: "clean", review: null,
  added: 0, removed: 0, changed_files: 0, checks: [], talk: [], omitted: 0,
};
const found: PullRequests = { place: "github.com/a/b", branch: "feat/x", default_base: "main", methods: ["squash"], subjects: ["feat: một", "fix: hai"], latest: null };

test("chặn merge khi nháp, xung đột, tụt sau, thiếu điều kiện hoặc GitHub chưa tính xong", () => {
  assert.equal(mergeBlocker(pull), undefined);
  assert.equal(mergeBlocker({ ...pull, merge_state: "unstable" }), undefined);
  assert.match(mergeBlocker({ ...pull, is_draft: true })!, /nháp/);
  assert.match(mergeBlocker({ ...pull, merge_state: "dirty" })!, /Xung đột với main/);
  for (const merge_state of ["behind", "blocked", "unknown"]) assert.ok(mergeBlocker({ ...pull, merge_state }));
});

test("trước khi merge nêu check hỏng, check đang chạy, yêu cầu sửa và commit lệch", () => {
  const checks = [check("a", "failed"), check("b", "running"), check("c", "running"), check("d", "passed")];
  assert.deepEqual(mergeWarnings({ ...pull, checks, review: "changes_requested" }, "khác"), ["1 check hỏng", "2 check đang chạy", "có yêu cầu sửa", "commit tại máy khác PR"]);
  assert.deepEqual(mergeWarnings(pull, "abc"), []);
  assert.deepEqual(sortChecks(checks.reverse()).map(({ name }) => name), ["a", "b", "c", "d"]);
  assert.equal(secondsOf(check("a", "passed")), 65);
  assert.equal(secondsOf({ ...check("a", "running"), completed_at: null }), undefined);
});

test("gộp check thành một ký hiệu và số đã đạt trên tổng như GitHub", () => {
  const progress = (...states: Check["state"][]) => checkProgress(states.map((state, index) => check(`${index}`, state)));
  assert.equal(progress(), undefined);
  assert.deepEqual(progress("passed", "running", "passed"), { state: "running", text: "2/3" });
  assert.deepEqual(progress("passed", "running", "failed"), { state: "failed", text: "1/3" });
  assert.deepEqual(progress("passed", "skipped"), { state: "passed", text: "2/2" });
  assert.deepEqual(progress("passed", "cancelled"), { state: "cancelled", text: "1/2" });
  assert.deepEqual(progress("skipped"), { state: "skipped", text: "1/1" });
});

test("check xếp theo workflow, workflow có job hỏng đứng trước", () => {
  const of = (name: string, workflow: string | null, state: Check["state"]) => ({ ...check(name, state), workflow });
  const groups = byWorkflow([of("a", "ci", "passed"), of("b", null, "passed"), of("c", "phát hành", "failed"), of("d", "ci", "running")]);
  assert.deepEqual(groups.map(({ workflow, checks }) => [workflow, checks.map(({ name }) => name)]), [["phát hành", ["c"]], ["ci", ["d", "a"]], [null, ["b"]]]);
});

test("PR nháp chỉ tính là nháp khi còn mở", () => {
  assert.equal(phaseOf(pull), "open");
  assert.equal(phaseOf({ ...pull, is_draft: true }), "draft");
  assert.equal(phaseOf({ ...pull, is_draft: true, state: "closed" }), "closed");
  assert.equal(phaseOf({ ...pull, state: "merged" }), "merged");
});

test("chỉ tạo được PR khi nhánh đã push hết và có tiêu đề", () => {
  const data = { branch: "feat/x", upstream: "origin/feat/x", ahead: 0 };
  assert.equal(createBlocker(data, found, "Tên"), undefined);
  assert.match(createBlocker({ ...data, ahead: 1 }, found, "Tên")!, /Push/);
  assert.match(createBlocker({ ...data, upstream: null }, found, "Tên")!, /Push/);
  assert.match(createBlocker({ ...data, branch: "khác" }, found, "Tên")!, /đọc lại/);
  assert.match(createBlocker({ ...data, branch: "main" }, { ...found, branch: "main" }, "Tên")!, /tạo nhánh/);
  assert.match(createBlocker(data, found, " ")!, /tiêu đề/);
});

test("bản nháp nội dung lấy từ các commit của nhánh", () => {
  assert.deepEqual(draftOf(found), { title: "feat: một", body: "- feat: một\n- fix: hai" });
  assert.deepEqual(draftOf({ ...found, subjects: ["chỉ một"] }), { title: "chỉ một", body: "" });
  assert.deepEqual(draftOf({ ...found, subjects: [] }), { title: "feat/x", body: "" });
});

test("check đang chờ vẫn tính là chưa xong và gộp thành chấm vàng", () => {
  const checks = [check("a", "passed"), check("b", "queued")];
  assert.deepEqual(checkProgress(checks), { state: "running", text: "1/2" });
  assert.deepEqual(checkProgress([...checks, check("c", "failed")]), { state: "failed", text: "1/3" });
  assert.deepEqual(mergeWarnings({ ...pull, checks }, "abc"), ["1 check đang chạy"]);
});
