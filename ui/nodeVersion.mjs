import { readFileSync } from "node:fs";

const numbers = (version) => version.split(".").map(Number);

export function versionProblem(required, running) {
  const lowest = /^>=(\d+\.\d+\.\d+)$/.exec(required)?.[1];
  if (!lowest) return `cannot read the Node.js version in package.json: ${required}`;
  const [wanted, found] = [numbers(lowest), numbers(running)];
  const at = [0, 1, 2].find((index) => wanted[index] !== found[index]);
  return at !== undefined && found[at] < wanted[at] ? `FLOW needs Node.js ${lowest} or later, but this is ${running}` : undefined;
}

export function requireNode() {
  const { engines } = JSON.parse(readFileSync(new URL("package.json", import.meta.url), "utf8"));
  const problem = versionProblem(engines.node, process.versions.node);
  if (!problem) return;
  console.error(`error: ${problem}`);
  process.exit(1);
}
