import { criteriaOf, hasDoneWhen, sections } from "./issue_text.mjs";

export const STATES = ["needs-triage", "needs-info", "needs-decision", "ready"];
const CREATION_WINDOW_MS = 60_000;
const CHECK = /\b(check|kiểm):\s*\S/i;
const FAILURE_CASE = /\((failure case|ca âm)\)/i;

const plain = (heading) => heading.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();

export function requiredHeadings(form) {
  return form
    .split(/^ {2}- type: /m)
    .slice(1)
    .filter((block) => /^\s+required: true$/m.test(block))
    .map((block) => block.match(/^ {6}label: (.+)$/m)[1].trim());
}

function formOf(issue, forms) {
  if (issue.labels.includes("source: ai-review")) return forms.review;
  if (issue.type === "Bug") return forms.bug;
  if (issue.type === "Feature") return forms.feature;
  return [];
}

export function formGaps(issue, forms) {
  const answered = new Set(
    sections(issue.body)
      .filter(({ text }) => text && text !== "_No response_")
      .map(({ heading }) => plain(heading)),
  );
  const gaps = formOf(issue, forms)
    .filter((heading) => !answered.has(plain(heading)))
    .map((heading) => `Section "${heading}" is missing or empty.`);
  return issue.type ? gaps : ["The issue type is not set: Bug, Feature or Task.", ...gaps];
}

export function readyGaps(issue) {
  const gaps = [];
  if (!issue.type) gaps.push("Set the issue type.");
  for (const prefix of ["area:", "priority:"]) {
    if (issue.labels.filter((label) => label.startsWith(prefix)).length !== 1) {
      gaps.push(`Add exactly one \`${prefix}\` label.`);
    }
  }
  if (!hasDoneWhen(issue.body)) return [...gaps, 'Add a "Done when" section with its criteria.'];

  const criteria = criteriaOf(issue.body);
  if (criteria.length === 0) gaps.push("Write each criterion as `- [ ] AC-1 …`.");
  const seen = new Set();
  for (const { id, text } of criteria) {
    if (seen.has(id)) gaps.push(`${id} is used twice.`);
    seen.add(id);
    if (!CHECK.test(text)) gaps.push(`${id} has no \`Check:\` line.`);
  }
  if (issue.type !== "Task" && criteria.length > 0 && !criteria.some(({ text }) => FAILURE_CASE.test(text))) {
    gaps.push("Mark at least one criterion with `(failure case)`.");
  }
  return gaps;
}

export function setAtCreation(issue, label) {
  const last = issue.stateEvents.findLast((event) => event.label === label);
  return Boolean(last) && Date.parse(last.at) - Date.parse(issue.createdAt) < CREATION_WINDOW_MS;
}

export function stateLabel(issue) {
  const present = STATES.filter((label) => issue.labels.includes(label));
  const latest = issue.stateEvents.findLast(({ label }) => present.includes(label))?.label;
  const chosen = latest ?? present[0] ?? "needs-triage";
  if (chosen !== "ready") return chosen;
  return setAtCreation(issue, "ready") || readyGaps(issue).length > 0 ? "needs-triage" : "ready";
}
