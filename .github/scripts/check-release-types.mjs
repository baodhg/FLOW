import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const DOCUMENTATION = new Set(['README.md', 'CHANGELOG.md', 'SECURITY.md', 'docs']);
const RELEASING = new Set(['feat', 'fix', 'perf', 'revert', 'deps']);
const RELEASE_PR = /^chore\(main\): release \d+\.\d+\.\d+/;
const HEADER = /^(\w+)(\([^)]*\))?(!)?: \S/;

function excludedBy(file, pattern) {
  const name = pattern.replace(/^\*\*\//, '');
  return file.split('/').includes(name);
}

export function shippedBehaviour(file, packageFiles) {
  const exclusions = packageFiles.filter((entry) => entry.startsWith('!')).map((entry) => entry.slice(1));
  if (exclusions.some((pattern) => excludedBy(file, pattern))) return false;
  return packageFiles
    .filter((entry) => !entry.startsWith('!') && !DOCUMENTATION.has(entry))
    .some((entry) => file === entry || file.startsWith(`${entry}/`));
}

export function releaseTypeProblems(commits, packageFiles) {
  const problems = [];
  for (const { title, files } of commits) {
    if (RELEASE_PR.test(title)) continue;
    const shipped = files.filter((file) => shippedBehaviour(file, packageFiles));
    if (!shipped.length) continue;
    const header = HEADER.exec(title);
    if (header && (header[3] || RELEASING.has(header[1]))) continue;
    problems.push(`"${title}" changes what users install (${shipped.slice(0, 3).join(', ')}${shipped.length > 3 ? ', …' : ''}) but its type does not produce a release. Use feat, fix, perf, revert, deps, or mark it breaking with "!".`);
  }
  return problems;
}

function git(args) {
  return execFileSync('git', args, { encoding: 'utf8' }).trim();
}

function commitsIn(base, head) {
  const log = git(['log', '--no-merges', '--format=%H%x00%s', `${base}..${head}`]);
  return log
    .split('\n')
    .filter(Boolean)
    .map((line) => {
      const [sha, title] = line.split('\0');
      const files = git(['diff-tree', '--no-commit-id', '--name-only', '-r', sha]).split('\n').filter(Boolean);
      return { title, files };
    });
}

function main() {
  const packageFiles = JSON.parse(fs.readFileSync('package.json', 'utf8')).files || [];
  const base = process.env.RANGE_BASE || 'origin/main';
  const head = process.env.RANGE_HEAD || 'HEAD';
  const commits = commitsIn(base, head);
  if (process.env.PR_TITLE) {
    const files = git(['diff', '--name-only', `${base}...${head}`]).split('\n').filter(Boolean);
    commits.push({ title: process.env.PR_TITLE, files });
  }
  const problems = releaseTypeProblems(commits, packageFiles);
  console.log(`${commits.length} title(s) checked against the files they change`);
  for (const problem of problems) console.error(problem);
  process.exitCode = problems.length ? 1 : 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
