import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";

const MAINTAINERS = new Set(["OWNER", "MEMBER", "COLLABORATOR"]);
const VERIFICATION = /^(verification|kiểm|kiểm tra|đã kiểm)$/i;
const TEMPLATE_PROMPTS = new Set([
  "How did you test it, and on which operating system?",
  "If this fixes an issue, list each of its criteria with the test, command or image that proves it.",
]);
const CHECKABLE = /https?:\/\/\S+|#\d+|\b[0-9a-f]{7,40}\b|`[^`]+`/;

const QUERY = `query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    issue(number: $number) {
      state
      stateReason
      authorAssociation
      author { login }
      duplicateOf { number }
      comments(last: 100) { nodes { body authorAssociation createdAt } }
      closedByPullRequestsReferences(first: 20, includeClosedPrs: true) {
        nodes { body merged mergedAt }
      }
      closings: timelineItems(last: 1, itemTypes: [CLOSED_EVENT]) {
        nodes { ... on ClosedEvent { actor { login } } }
      }
      reopenings: timelineItems(last: 1, itemTypes: [REOPENED_EVENT]) {
        nodes { ... on ReopenedEvent { createdAt } }
      }
    }
  }
}`;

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
      const verified = issue.pulls.some(
        (pull) => pull.merged && current(pull.mergedAt) && verificationOf(pull.body),
      );
      if (verified || statements("Evidence").some((text) => CHECKABLE.test(text))) return null;
      return "Closing as completed needs a linked, merged pull request with a filled Verification section, or a maintainer comment that starts with `Evidence:` and includes a link, a commit, an issue or pull request number, or a command with its result.";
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

function fromGitHub(node) {
  const closer = node.closings.nodes[0]?.actor?.login;
  return {
    stateReason: node.stateReason,
    duplicateOf: node.duplicateOf?.number ?? null,
    reopenedAt: node.reopenings.nodes[0]?.createdAt ?? null,
    withdrawnByReporter:
      Boolean(closer) &&
      closer === node.author?.login &&
      !MAINTAINERS.has(node.authorAssociation),
    comments: node.comments.nodes,
    pulls: node.closedByPullRequestsReferences.nodes,
  };
}

function gh(...args) {
  return execFileSync("gh", args, { encoding: "utf8" });
}

function check(repository, number, apply) {
  const [owner, name] = repository.split("/");
  const reply = JSON.parse(
    gh(
      "api", "graphql",
      "-f", `query=${QUERY}`,
      "-f", `owner=${owner}`,
      "-f", `name=${name}`,
      "-F", `number=${number}`,
    ),
  );
  const node = reply.data.repository.issue;
  if (node.state !== "CLOSED") {
    console.log(`#${number} is open`);
    return;
  }
  const missing = missingProof(fromGitHub(node));
  console.log(missing ? `#${number}: ${missing}` : `#${number} has its proof`);
  if (missing && apply) {
    gh(
      "issue", "reopen", String(number),
      "--repo", repository,
      "--comment", `Reopened. ${missing} Add the comment first, then close again.`,
    );
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [repository, number, mode] = process.argv.slice(2);
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository ?? "") || !/^\d+$/.test(number ?? "")) {
    console.error("usage: issue_closure.mjs <owner/repo> <issue number> [--apply]");
    process.exit(2);
  }
  check(repository, number, mode === "--apply");
}
