import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../..", import.meta.url)).replace(/\/$/, "");
const CARGO = resolve(process.env.CARGO_HOME ?? join(homedir(), ".cargo"));

export function remapping({ root, cargo, home }) {
  const prefixes = [[home, "/home"], [cargo, "/cargo"], [root, "/flow"]];
  return {
    CARGO_ENCODED_RUSTFLAGS: [...prefixes.map(([from, to]) => `--remap-path-prefix=${from}=${to}`), "-Clink-arg=-Wl,-S"].join("\x1f"),
    CFLAGS: prefixes.map(([from, to]) => `-ffile-prefix-map=${from}=${to}`).join(" "),
  };
}

export function leakedPaths(files, folders) {
  return files.flatMap(({ name, bytes }) => folders.flatMap((folder) => {
    const wanted = Buffer.from(folder);
    let count = 0;
    for (let at = bytes.indexOf(wanted); at >= 0; at = bytes.indexOf(wanted, at + wanted.length)) count += 1;
    return count ? [`${name} contains ${folder} ${count} times`] : [];
  }));
}

const numbers = (version) => version.split(".").map(Number);
const isLower = (one, other) => {
  const [a, b] = [numbers(one), numbers(other)];
  const at = [0, 1, 2].find((index) => (a[index] ?? 0) !== (b[index] ?? 0));
  return at !== undefined && (a[at] ?? 0) < (b[at] ?? 0);
};

export function versionProblems(declared, binaries) {
  if (!/^\d+(\.\d+){0,2}$/.test(declared)) return [`cannot read LSMinimumSystemVersion: ${declared || "empty"}`];
  return binaries.flatMap(({ name, minos }) => {
    if (!minos.length) return [`cannot read the minimum system of ${name}`];
    return minos.filter((version) => isLower(declared, version)).map((version) => `the bundle declares macOS ${declared} but ${name} needs ${version}`);
  });
}

export const minimumSystems = (loadCommands) => [...loadCommands.matchAll(/^\s*minos (\S+)$/gm)].map(([, version]) => version);

function run(program, args, options = {}) {
  const done = spawnSync(program, args, { encoding: "utf8", ...options });
  if (done.error) throw new Error(`cannot run ${program}: ${done.error.message}`);
  if (done.status !== 0) throw new Error(`${program} ${args.join(" ")} stopped with ${done.status ?? done.signal}\n${done.stderr ?? ""}`);
  return done.stdout;
}

export function check(app, programs, folders) {
  const inside = readdirSync(app, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile()).map((entry) => join(entry.parentPath, entry.name));
  const paths = [...inside, ...programs];
  const files = paths.map((path) => ({ name: path.startsWith(app) ? path.slice(app.length + 1) : basename(path), path, bytes: readFileSync(path) }));
  const binaries = files.filter(({ bytes }) => [0xfeedfacf, 0xcafebabe].includes(bytes.length > 4 ? (bytes.readUInt32LE(0) === 0xfeedfacf ? 0xfeedfacf : bytes.readUInt32BE(0)) : 0));
  const declared = run("plutil", ["-extract", "LSMinimumSystemVersion", "raw", join(app, "Contents/Info.plist")]).trim();
  return {
    hashes: files.map(({ name, bytes }) => `${createHash("sha256").update(bytes).digest("hex")}  ${name}`).sort((a, b) => a.slice(66).localeCompare(b.slice(66))),
    problems: [
      ...(binaries.length ? [] : ["the bundle has no program"]),
      ...leakedPaths(files, folders),
      ...versionProblems(declared, binaries.map(({ name, path }) => ({ name, minos: minimumSystems(run("otool", ["-l", path])) }))),
    ],
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    const target = resolve(ROOT, process.env.CARGO_TARGET_DIR ?? "target");
    const folders = { root: ROOT, cargo: CARGO, home: homedir() };
    if (process.argv[2] !== "check") {
      const env = { ...process.env, ...remapping(folders) };
      run("cargo", ["tauri", "build", "--", "--locked"], { cwd: join(ROOT, "desk"), env, stdio: "inherit" });
      run("cargo", ["build", "--locked", "--release", "-p", "flow-local"], { cwd: ROOT, env, stdio: "inherit" });
    }
    const { hashes, problems } = check(join(target, "release/bundle/macos/FLOW.app"), [join(target, "release/flow-local")], [...new Set(Object.values(folders))]);
    console.log(hashes.join("\n"));
    for (const problem of problems) console.error(`error: ${problem}`);
    process.exitCode = problems.length ? 1 : 0;
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exitCode = 1;
  }
}
