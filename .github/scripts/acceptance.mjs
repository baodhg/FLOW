import { execFileSync, spawn } from "node:child_process";
import { closeSync, existsSync, mkdtempSync, openSync, readFileSync, writeFileSync } from "node:fs";
import { arch, tmpdir } from "node:os";
import { isAbsolute, join, relative } from "node:path";
import { assess, GATES, parseMatrix, scorecard, testTargets } from "./acceptance_rules.mjs";

const USAGE = `usage:
  acceptance.mjs run <record.json>              run every local check on this commit
  acceptance.mjs github <commit> <record.json>  read CI jobs and open high-priority issues
  acceptance.mjs check <commit> [--issue <number>] <record.json>...`;
const MATRIX = "docs/architecture/acceptance.md";
const LARGE = 256 * 1024 * 1024;

const read = (program, ...args) => execFileSync(program, args, { encoding: "utf8", maxBuffer: LARGE, stdio: ["ignore", "pipe", "inherit"] }).trim();
const root = read("git", "rev-parse", "--show-toplevel");
const state = () => ({ sha: read("git", "-C", root, "rev-parse", "HEAD"), isClean: read("git", "-C", root, "status", "--porcelain") === "" });

function save(path, record) {
  if (existsSync(path)) throw new Error(`${path} already exists; keep every run in its own file`);
  writeFileSync(path, `${JSON.stringify(record, null, 2)}\n`);
  console.log(`wrote ${path}`);
}

function runGate({ id, directory = ".", command }, logs) {
  const log = join(logs, `${id}.log`);
  const output = openSync(log, "w");
  const started = Date.now();
  return new Promise((done) => {
    const child = spawn(command[0], command.slice(1), { cwd: join(root, directory), stdio: ["ignore", output, output] });
    const finish = (exit, reason) => {
      closeSync(output);
      const seconds = Math.round((Date.now() - started) / 1000);
      console.log(`${id}: ${exit === 0 ? "passed" : `failed (${reason})`} in ${seconds} s`);
      done({ id, command: command.join(" "), directory, exit, seconds, log });
    };
    child.once("error", (error) => finish(-1, error.message));
    child.once("exit", (code, signal) => finish(code ?? -1, signal ?? `exit ${code}`));
  });
}

function builtTests() {
  const messages = read("cargo", "test", "--locked", "--workspace", "--no-run", "--message-format=json");
  return new Map(
    messages
      .split("\n")
      .filter((line) => line.startsWith("{"))
      .map((line) => JSON.parse(line))
      .filter(({ executable, profile }) => executable && profile?.test)
      .map(({ executable, target }) => [executable, relative(root, target.src_path)]),
  );
}

async function run(path) {
  const before = state();
  if (!before.isClean) throw new Error("commit or stash every change first; the record names one commit");
  const logs = mkdtempSync(join(tmpdir(), "flow-acceptance-"));
  const startedAt = new Date().toISOString();
  const gates = [];
  for (const stage of [...new Set(GATES.map((gate) => gate.stage))]) {
    gates.push(...(await Promise.all(GATES.filter((gate) => gate.stage === stage).map((gate) => runGate(gate, logs)))));
  }
  const targets = builtTests();
  const tests = gates
    .filter(({ id }) => id.startsWith("rust-tests-"))
    .flatMap(({ log }) => testTargets(readFileSync(log, "utf8"), targets, root));
  const after = state();
  const isMac = process.platform === "darwin";
  save(path, {
    kind: "local",
    sha: before.sha,
    clean: after.isClean && after.sha === before.sha,
    startedAt,
    finishedAt: new Date().toISOString(),
    platform: { os: isMac ? "macOS" : process.platform, release: isMac ? read("sw_vers", "-productVersion") : read("uname", "-r"), arch: arch() },
    tools: { cargo: read("cargo", "--version"), node: process.version, git: read("git", "--version") },
    gates: gates.map(({ log: _, ...gate }) => gate),
    tests,
  });
  console.log(`logs: ${logs}`);
  if (gates.some(({ exit }) => exit !== 0)) process.exitCode = 1;
}

function github(sha, path) {
  const runs = JSON.parse(read("gh", "api", `repos/{owner}/{repo}/commits/${sha}/check-runs?per_page=100`)).check_runs;
  const issues = JSON.parse(read("gh", "issue", "list", "--state", "open", "--label", "priority: high", "--limit", "1000", "--json", "number"));
  save(path, {
    kind: "github",
    sha,
    readAt: new Date().toISOString(),
    jobs: runs.map(({ name, conclusion, html_url }) => ({ name, conclusion, url: html_url })),
    openHighPriority: issues.map(({ number }) => number),
  });
}

function check(sha, args) {
  const at = args.indexOf("--issue");
  const acceptanceIssue = at < 0 ? undefined : Number(args.splice(at, 2)[1]);
  const matrix = parseMatrix(read("git", "-C", root, "show", `${sha}:${MATRIX}`));
  const card = assess(matrix, args.map((path) => JSON.parse(readFileSync(path, "utf8"))), sha, { acceptanceIssue });
  console.log(scorecard(card));
  if (!card.accepted) process.exitCode = 1;
}

const [action, ...args] = process.argv.slice(2);
if (action === "run" && args.length === 1) {
  const fromRoot = relative(root, args[0]);
  if (!isAbsolute(args[0]) || !fromRoot.startsWith("..")) throw new Error("write the record to an absolute path outside the repository");
  await run(args[0]);
} else if (action === "github" && args.length === 2) {
  github(...args);
} else if (action === "check" && args.length >= 1) {
  check(args[0], args.slice(1));
} else {
  console.error(USAGE);
  process.exitCode = 2;
}
