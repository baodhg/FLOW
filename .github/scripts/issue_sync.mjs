import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { MAINTAINERS, missingProof, pullGap } from "./issue_closure.mjs";
import { formGaps, readyGaps, requiredHeadings, setAtCreation, STATES, stateLabel } from "./issue_intake.mjs";

const FORM_MARKER = "<!-- issue-form -->";

const ISSUE = `query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    issue(number: $number) {
      state stateReason body createdAt authorAssociation
      author { login }
      issueType { name }
      labels(first: 100) { nodes { name } }
      duplicateOf { number }
      comments(last: 100) { nodes { databaseId body authorAssociation createdAt author { login } } }
      closedByPullRequestsReferences(first: 20, includeClosedPrs: true) {
        nodes { body merged mergedAt }
      }
      closings: timelineItems(last: 1, itemTypes: [CLOSED_EVENT]) {
        nodes { ... on ClosedEvent { actor { login } } }
      }
      reopenings: timelineItems(last: 1, itemTypes: [REOPENED_EVENT]) {
        nodes { ... on ReopenedEvent { createdAt } }
      }
      labelings: timelineItems(last: 100, itemTypes: [LABELED_EVENT]) {
        nodes { ... on LabeledEvent { createdAt label { name } } }
      }
    }
  }
}`;

const PULL = `query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      body
      closingIssuesReferences(first: 50) { nodes { number body } }
    }
  }
}`;

const [mode, repository, number, flag] = process.argv.slice(2);
if (!["issue", "pull"].includes(mode) || !/^[\w.-]+\/[\w.-]+$/.test(repository ?? "") || !/^\d+$/.test(number ?? "")) {
  console.error("usage: issue_sync.mjs issue|pull <owner/repo> <number> [--apply]");
  process.exit(2);
}

const gh = (...args) => execFileSync("gh", args, { encoding: "utf8" });

function write(description, ...args) {
  console.log(`${flag === "--apply" ? "do" : "would"}: ${description}`);
  if (flag === "--apply") gh(...args);
}

function read(query) {
  const [owner, name] = repository.split("/");
  const reply = gh(
    "api", "graphql", "-f", `query=${query}`,
    "-f", `owner=${owner}`, "-f", `name=${name}`, "-F", `number=${number}`,
  );
  return JSON.parse(reply).data.repository;
}

function issueFrom(node) {
  const closer = node.closings.nodes[0]?.actor?.login;
  return {
    body: node.body,
    type: node.issueType?.name ?? null,
    labels: node.labels.nodes.map((label) => label.name),
    createdAt: node.createdAt,
    stateEvents: node.labelings.nodes
      .filter((event) => STATES.includes(event.label?.name))
      .map((event) => ({ label: event.label.name, at: event.createdAt })),
    stateReason: node.stateReason,
    duplicateOf: node.duplicateOf?.number ?? null,
    reopenedAt: node.reopenings.nodes[0]?.createdAt ?? null,
    withdrawnByReporter:
      Boolean(closer) && closer === node.author?.login && !MAINTAINERS.has(node.authorAssociation),
    comments: node.comments.nodes,
    pulls: node.closedByPullRequestsReferences.nodes,
  };
}

function setStates(issue, wanted) {
  const extra = STATES.filter((label) => label !== wanted && issue.labels.includes(label));
  const add = wanted && !issue.labels.includes(wanted) ? ["--add-label", wanted] : [];
  const remove = extra.length > 0 ? ["--remove-label", extra.join(",")] : [];
  if (add.length + remove.length === 0) return;
  write(`state ${wanted ?? "none"}`, "issue", "edit", number, "--repo", repository, ...add, ...remove);
}

function syncFormComment(issue) {
  const path = (name) => new URL(`../ISSUE_TEMPLATE/${name}.yml`, import.meta.url);
  const headings = (name) => requiredHeadings(readFileSync(path(name), "utf8"));
  const gaps = formGaps(issue, {
    bug: headings("bug_report"),
    feature: headings("feature_request"),
    review: headings("review_finding"),
  });
  const old = issue.comments.find(
    (comment) => comment.author?.login === "github-actions" && comment.body.startsWith(FORM_MARKER),
  );
  const list = gaps.map((gap) => `- ${gap}`).join("\n");
  const body = `${FORM_MARKER}\nThis issue does not follow its form yet:\n\n${list}\n\nEdit the issue and this comment goes away.`;
  const comments = `repos/${repository}/issues`;
  if (gaps.length === 0) {
    if (old) write("remove form comment", "api", "-X", "DELETE", `${comments}/comments/${old.databaseId}`);
  } else if (!old) {
    write(`form comment\n${list}`, "api", `${comments}/${number}/comments`, "-f", `body=${body}`);
  } else if (old.body !== body) {
    write(`form comment\n${list}`, "api", "-X", "PATCH", `${comments}/comments/${old.databaseId}`, "-f", `body=${body}`);
  }
}

function syncOpen(issue) {
  const wanted = stateLabel(issue);
  if (issue.labels.includes("ready") && wanted === "needs-triage") {
    const gaps = readyGaps(issue);
    if (setAtCreation(issue, "ready")) gaps.unshift("A maintainer adds `ready` after reading the issue, not while creating it.");
    const body = `Not ready yet:\n\n${gaps.map((gap) => `- ${gap}`).join("\n")}`;
    write(body, "issue", "comment", number, "--repo", repository, "--body", body);
  }
  setStates(issue, wanted);
  syncFormComment(issue);
}

function syncClosed(issue) {
  const missing = missingProof(issue);
  if (!missing) {
    console.log(`#${number} has its proof`);
    setStates(issue, null);
    return;
  }
  const body = `Reopened. ${missing} Add the comment first, then close again.`;
  write(body, "issue", "reopen", number, "--repo", repository, "--comment", body);
}

if (mode === "pull") {
  const { body, closingIssuesReferences } = read(PULL).pullRequest;
  const gap = pullGap({ body, closes: closingIssuesReferences.nodes });
  console.log(gap ?? `#${number} can close ${closingIssuesReferences.nodes.length} issues`);
  process.exitCode = gap ? 1 : 0;
} else {
  const node = read(ISSUE).issue;
  if (node.state === "CLOSED") syncClosed(issueFrom(node));
  else syncOpen(issueFrom(node));
}
