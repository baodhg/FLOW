import { unprovenCriteria } from "./issue_text.mjs";

export const MAINTAINERS = new Set(["OWNER", "MEMBER", "COLLABORATOR"]);
const VERIFICATION = /^(verification|kiểm|kiểm tra|đã kiểm)$/i;
const TEMPLATE_PROMPTS = new Set([
  "How did you test it, and on which operating system?",
  "If this fixes an issue, list each of its criteria with the test, command or image that proves it.",
]);
const CHECKABLE = /https?:\/\/\S+|#\d+|\b[0-9a-f]{7,40}\b|`[^`]+`/;

function verificationOf(body) {
  const lines = (body ?? "").split(/\r?\n/);
  const start = lines.findIndex(
    (line) => line.startsWith("## ") && VERIFICATION.test(line.slice(3).trim()),
  );
  if (start < 0) return "";
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line.startsWith("## "));
  return (end < 0 ? rest : rest.slice(0, end))
    .filter((line) => !TEMPLATE_PROMPTS.has(line.trim()) && !/^\s*- \[ \]/.test(line))
    .join("\n")
    .trim();
}

function statement(body, keyword) {
  return body.trim().startsWith(`${keyword}:`)
    ? body.trim().slice(keyword.length + 1).trim()
    : "";
}

export function missingProof(issue) {
  const current = (date) => !issue.reopenedAt || date > issue.reopenedAt;
  const statements = (keyword) =>
    issue.comments
      .filter((comment) => MAINTAINERS.has(comment.authorAssociation) && current(comment.createdAt))
      .map((comment) => statement(comment.body, keyword))
      .filter(Boolean);

  switch (issue.stateReason) {
    case "COMPLETED": {
      const proofs = [
        ...issue.pulls
          .filter((pull) => pull.merged && current(pull.mergedAt))
          .map((pull) => verificationOf(pull.body))
          .filter(Boolean),
        ...statements("Evidence").filter((text) => CHECKABLE.test(text)),
      ];
      if (proofs.length === 0) {
        return "Closing as completed needs a linked, merged pull request with a filled Verification section, or a maintainer comment that starts with `Evidence:` and includes a link, a commit, an issue or pull request number, or a command with its result.";
      }
      const unproven = unprovenCriteria(issue.body, proofs.join("\n"));
      return unproven.length > 0
        ? `The proof does not mention ${unproven.join(", ")}. Name each criterion in an \`Evidence:\` comment.`
        : null;
    }
    case "NOT_PLANNED":
      if (issue.withdrawnByReporter || statements("Reason").length > 0) return null;
      return "Closing as not planned needs a maintainer comment that starts with `Reason:`.";
    case "DUPLICATE":
      if (issue.duplicateOf) return null;
      return "Closing as a duplicate needs the original issue. Choose it when closing.";
    default:
      throw new Error(`unknown close reason: ${issue.stateReason}`);
  }
}

export function pullGap({ body, closes }) {
  if (closes.length === 0) return null;
  const verification = verificationOf(body);
  if (!verification) return "This pull request closes an issue, so its Verification section must be filled in.";
  const gaps = closes
    .map((issue) => ({ number: issue.number, ids: unprovenCriteria(issue.body, verification) }))
    .filter(({ ids }) => ids.length > 0)
    .map(({ number, ids }) => `#${number}: ${ids.join(", ")}`);
  return gaps.length > 0 ? `The Verification section does not mention ${gaps.join("; ")}.` : null;
}
