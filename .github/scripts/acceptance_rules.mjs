import { resolve } from "node:path";

const FULL_COMMIT = /^[0-9a-f]{40}$/;
const UBUNTU_JOB = "check (ubuntu-latest)";
const HOSTED_MAC_JOB = "desk";
const ATTESTED = "attested:";
const COLUMNS = 7;
const CORE_CRATES = ["flow-local", "flow-terminal", "flow-web"];

export const GATES = [
  { id: "ui-install", stage: 1, directory: "ui", command: ["npm", "ci"] },
  { id: "format", stage: 1, command: ["cargo", "fmt", "--all", "--check"] },
  { id: "scripts", stage: 1, command: ["sh", "-c", "node --test .github/scripts/*.test.mjs"] },
  { id: "typecheck", stage: 2, directory: "ui", command: ["npm", "run", "typecheck"] },
  { id: "ui-tests", stage: 2, directory: "ui", command: ["npm", "test"] },
  { id: "ui-build", stage: 2, directory: "ui", command: ["npm", "run", "build"] },
  { id: "clippy", stage: 3, command: ["cargo", "clippy", "--locked", "--workspace", "--all-targets", "--", "-D", "warnings"] },
  { id: "ui-interaction", stage: 4, directory: "ui", command: ["npm", "run", "interaction"] },
  { id: "rust-tests-core", stage: 5, command: ["cargo", "test", "--locked", "--no-fail-fast", ...CORE_CRATES.flatMap((name) => ["-p", name])] },
  { id: "rust-tests-desk", stage: 5, command: ["cargo", "test", "--locked", "--no-fail-fast", "--workspace", ...CORE_CRATES.flatMap((name) => ["--exclude", name])] },
];

const isRustTest = ({ id }) => id.startsWith("rust-tests-");
export const testListings = () => GATES.filter(isRustTest).map(({ command }) => [...command.slice(1), "--no-run", "--message-format=json"]);

const quoted = (cell) => [...cell.matchAll(/`([^`]+)`/g)].map(([, text]) => text);

export function parseMatrix(markdown) {
  const rows = markdown
    .split("\n")
    .filter((line) => line.startsWith("| "))
    .slice(1)
    .map((line) => {
      const cells = line.trim().replace(/^\||\|$/g, "").split("|").map((cell) => cell.trim());
      if (cells.length !== COLUMNS || cells.some((cell) => !cell)) throw new Error(`incomplete matrix row: ${line}`);
      const [id, scope, invariant, sources, owners, evidence, limits] = cells;
      if (quoted(evidence).length === 0) throw new Error(`${id} names no evidence`);
      return { id, scope, invariant, sources, owners: quoted(owners), evidence: quoted(evidence), limits };
    });
  if (rows.length === 0) throw new Error("the matrix has no rows");
  if (new Set(rows.map(({ id }) => id)).size !== rows.length) throw new Error("the matrix repeats an ID");
  return rows;
}

const worst = (statuses) => ["failed", "missing"].find((status) => statuses.includes(status)) ?? "passed";
const combined = (statuses) => (statuses.includes("failed") ? "failed" : statuses.includes("passed") ? "passed" : "missing");

function refusal(record, sha) {
  if (record.sha !== sha) return `${record.kind} record is for ${record.sha}, not ${sha}`;
  if (record.kind === "local" && !record.clean) return "local record was made on a tree with uncommitted changes";
  if (record.kind === "local" && record.platform?.os !== "macOS") return `local record is from ${record.platform?.os}, not macOS`;
  return ["local", "github", "attested"].includes(record.kind) ? null : `unknown record kind: ${record.kind}`;
}

function attestationStatus({ result, by, at, evidence }) {
  if (result === "fail") return "failed";
  return result === "pass" && by && at && evidence ? "passed" : "missing";
}

export function assess(rows, records, sha, { acceptanceIssue } = {}) {
  if (!FULL_COMMIT.test(sha)) throw new Error("the candidate must be a full commit ID");
  const rejected = records.map((record) => refusal(record, sha)).filter(Boolean);
  const usable = records.filter((record) => !refusal(record, sha));
  const of = (kind) => usable.filter((record) => record.kind === kind);
  const gateStatus = (id) =>
    combined(of("local").flatMap(({ gates }) => gates.filter((gate) => gate.id === id)).map(({ exit }) => (exit === 0 ? "passed" : "failed")));
  const testStatus = (target) =>
    combined(
      of("local")
        .flatMap(({ tests }) => tests.filter((one) => one.target === target))
        .map(({ passed, failed }) => (failed > 0 ? "failed" : passed > 0 ? "passed" : "missing")),
    );
  const attestedStatus = (id) =>
    combined(of("attested").flatMap(({ attestations }) => attestations.filter((one) => one.id === id)).map(attestationStatus));
  const jobs = (name) => of("github").flatMap((record) => record.jobs.filter((job) => job.name === name));

  const evidenceOf = (id) => {
    if (id.startsWith(ATTESTED)) return { id, kind: "attested", status: attestedStatus(id.slice(ATTESTED.length)) };
    const isGate = GATES.some((gate) => gate.id === id);
    return { id, kind: "machine", status: isGate ? gateStatus(id) : testStatus(id) };
  };
  const judged = rows.map((row) => {
    const evidence = row.evidence.map(evidenceOf);
    return { ...row, evidence, status: worst(evidence.map(({ status }) => status)) };
  });
  const ubuntu = jobs(UBUNTU_JOB).map(({ conclusion }) => (conclusion === "success" ? "passed" : conclusion ? "failed" : "missing"));
  const gates = [...GATES.map(({ id }) => ({ id, status: gateStatus(id) })), { id: UBUNTU_JOB, status: combined(ubuntu) }];
  const unresolved = [...new Set(of("github").flatMap(({ openHighPriority }) => openHighPriority))].filter((number) => number !== acceptanceIssue);
  return {
    sha,
    accepted: rejected.length === 0 && unresolved.length === 0 && worst([...judged, ...gates].map(({ status }) => status)) === "passed",
    rows: judged,
    gates,
    hostedMac: jobs(HOSTED_MAC_JOB).at(-1)?.conclusion ?? "missing",
    unresolved,
    rejected,
  };
}

export function testTargets(log, targets, root) {
  const results = [];
  let current = null;
  for (const line of log.split("\n")) {
    const binary = /^\s+Running .* \((.+)\)$/.exec(line)?.[1];
    if (binary) {
      const target = targets.get(resolve(root, binary));
      if (!target) throw new Error(`cannot tell which test file ${binary} was built from`);
      current = { target, passed: 0, failed: 0, ignored: 0 };
      results.push(current);
    } else if (/^\s+Doc-tests /.test(line)) {
      current = null;
    }
    const counts = /^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;/.exec(line);
    if (current && counts) {
      current.passed += Number(counts[1]);
      current.failed += Number(counts[2]);
      current.ignored += Number(counts[3]);
    }
  }
  return results;
}

export function scorecard({ sha, accepted, rows, gates, hostedMac, unresolved, rejected }) {
  return [
    `Candidate: ${sha}`,
    `Verdict: ${accepted ? "all evidence present; the maintainer still decides" : "not accepted"}`,
    "",
    "| ID | Scope | Status | Evidence | Accepted limits |",
    "|---|---|---|---|---|",
    ...rows.map((row) => `| ${row.id} | ${row.scope} | ${row.status} | ${row.evidence.map(({ id, kind, status }) => `${id} (${kind}): ${status}`).join("<br>")} | ${row.limits} |`),
    "",
    ...gates.map(({ id, status }) => `- ${id}: ${status}`),
    `- hosted macOS, informative only: ${hostedMac}`,
    `- open high-priority issues: ${unresolved.length ? unresolved.map((number) => `#${number}`).join(", ") : "none recorded"}`,
    ...rejected.map((reason) => `- rejected: ${reason}`),
  ].join("\n");
}
