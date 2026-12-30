import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { formGaps, readyGaps, requiredHeadings, stateLabel } from "./issue_intake.mjs";

const form = (name) =>
  requiredHeadings(readFileSync(new URL(`../ISSUE_TEMPLATE/${name}.yml`, import.meta.url), "utf8"));

const FORMS = {
  bug: form("bug_report"),
  feature: form("feature_request"),
  review: form("review_finding"),
};

const filled = (headings) => headings.map((heading) => `### ${heading}\n\nSomething`).join("\n\n");

const DONE = `### Done when

- [ ] AC-1 Searching lists the other results
      Check: test \`a\`
- [ ] AC-2 (failure case) A missing path gives an error
      Check: exit status is not zero`;

const issue = (extra = {}) => ({
  type: "Bug",
  labels: ["area: core", "priority: high"],
  body: DONE,
  createdAt: "2027-01-01T00:00:00Z",
  stateEvents: [],
  ...extra,
});

test("mục bắt buộc đọc từ chính mẫu issue", () => {
  assert.deepEqual(FORMS.review, [
    "Commit reviewed",
    "Location",
    "What is wrong, and what happens to the user?",
    "Proof",
    "How was it checked?",
    "Tool and model",
  ]);
  assert.ok(FORMS.bug.includes("Steps to reproduce"));
  assert.ok(!FORMS.bug.includes("Output"));
  assert.ok(FORMS.feature.length > 0);
});

test("issue đủ mục của mẫu thì không thiếu gì", () => {
  assert.deepEqual(formGaps(issue({ body: filled(FORMS.bug) }), FORMS), []);
  assert.deepEqual(formGaps(issue({ type: "Feature", body: filled(FORMS.feature) }), FORMS), []);
  const review = { labels: ["source: ai-review"], body: filled(FORMS.review) };
  assert.deepEqual(formGaps(issue(review), FORMS), []);
  assert.deepEqual(formGaps(issue({ type: "Task", body: "Any" }), FORMS), []);
});

test("tên mục khác dấu câu hoặc cấp tiêu đề vẫn được nhận", () => {
  const body = filled(FORMS.review)
    .replace("What is wrong, and what happens to the user?", "What is wrong and what happens to the user")
    .replaceAll("### ", "## ");
  assert.deepEqual(formGaps(issue({ labels: ["source: ai-review"], body }), FORMS), []);
});

test("issue tạo qua API thiếu Type hoặc thiếu mục thì bị nêu tên", () => {
  assert.match(formGaps(issue({ type: null }), FORMS).join(), /type/i);
  const gaps = formGaps(issue({ labels: ["source: ai-review"], body: "### Proof\n\n_No response_" }), FORMS);
  assert.equal(gaps.length, FORMS.review.length);
  assert.ok(gaps.some((gap) => gap.includes("Proof")));
  assert.ok(formGaps(issue({ body: null }), FORMS).length > 0);
});

test("tiêu đề nằm trong khối mã không được tính là mục", () => {
  const body = `\`\`\`\n${filled(FORMS.bug)}\n\`\`\``;
  assert.equal(formGaps(issue({ body }), FORMS).length, FORMS.bug.length);
});

test("issue đủ Type, nhãn và tiêu chí thì được ready", () => {
  assert.deepEqual(readyGaps(issue()), []);
  const vietnamese = DONE.replace("Done when", "Xong khi nào")
    .replaceAll("Check:", "Kiểm:")
    .replace("failure case", "ca âm");
  assert.deepEqual(readyGaps(issue({ body: vietnamese })), []);
});

test("thiếu một điều kiện thì chưa ready", () => {
  const cases = [
    [{ type: null }, /type/i],
    [{ labels: ["priority: high"] }, /area:/],
    [{ labels: ["area: core", "area: desk", "priority: high"] }, /area:/],
    [{ labels: ["area: core"] }, /priority:/],
    [{ body: "No criteria" }, /Done when/],
    [{ body: "### Done when\n\nIt works" }, /AC-/],
    [{ body: DONE.replace("Check: test `a`", "") }, /AC-1/],
    [{ body: DONE.replace("AC-2", "AC-1") }, /AC-1/],
    [{ body: DONE.replace("(failure case) ", "") }, /failure case/],
  ];
  for (const [extra, expected] of cases) {
    assert.match(readyGaps(issue(extra)).join("\n"), expected, JSON.stringify(extra));
  }
});

test("việc không đổi hành vi thì không cần ca âm", () => {
  assert.deepEqual(readyGaps(issue({ type: "Task", body: DONE.replace("(failure case) ", "") })), []);
});

test("mỗi issue mở chỉ có một nhãn trạng thái, nhãn gắn sau cùng thắng", () => {
  const events = [
    { label: "needs-triage", at: "2027-01-01T00:00:05Z" },
    { label: "needs-info", at: "2027-01-02T00:00:00Z" },
  ];
  const both = issue({ labels: ["needs-triage", "needs-info"], stateEvents: events });
  assert.equal(stateLabel(both), "needs-info");
  assert.equal(stateLabel(issue()), "needs-triage");
});

test("ready gắn ngay lúc tạo hoặc khi còn thiếu thì quay về chờ phân loại", () => {
  const labels = [...issue().labels, "ready"];
  const at = (time) => issue({ labels, stateEvents: [{ label: "ready", at: time }] });
  assert.equal(stateLabel(at("2027-01-01T00:00:03Z")), "needs-triage");
  assert.equal(stateLabel(at("2027-01-01T01:00:00Z")), "ready");
  assert.equal(stateLabel({ ...at("2027-01-01T01:00:00Z"), body: "" }), "needs-triage");
});

test("mọi nhãn mà mẫu và mã dùng đều được giải thích trong CONTRIBUTING", () => {
  const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
  const guide = read("../../CONTRIBUTING.md");
  const used = ["bug_report", "feature_request", "review_finding"].flatMap((name) =>
    read(`../ISSUE_TEMPLATE/${name}.yml`)
      .match(/^labels: \[(.+)\]$/m)[1]
      .split(",")
      .map((label) => label.trim().replaceAll('"', "")),
  );
  for (const label of [...used, "needs-info", "needs-decision", "ready"]) {
    assert.ok(guide.includes(`| \`${label}\` |`), label);
  }
});
