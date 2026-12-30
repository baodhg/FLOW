import { execFileSync, spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { existsSync, watch } from "node:fs";
import { mkdir, readdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { createServer } from "node:net";
import { createInterface } from "node:readline";
import { parseArgs } from "node:util";
import { context } from "esbuild";
import { at, page } from "./bundle.mjs";

const FIRST_PORT = 5190;
const PORTS = 20;
const CORE_DELAY = 400;
const PAGE_DELAY = 20;
const CORE = ["src", "desk", "terminal", "quit", "web"];
const GENERATED = /^desk\/(gen|permissions)\//;
const CHROME = "/Applications/Google Chrome.app";

const { values: options, positionals } = parseArgs({ allowPositionals: true, options: { "no-open": { type: "boolean" }, tab: { type: "boolean" } } });
const repository = at("..").replace(/\/$/, "");
const { target_directory: target } = JSON.parse(execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], { cwd: repository, encoding: "utf8" }));
const out = `${target}/web-ui`;
const folder = positionals[0] ?? repository;
const session = randomBytes(32).toString("hex");
const port = await freePort();
const seen = new Map();
let core;
let hasProblem = false;
let builtFrom;
let isStopping = false;
let unusedCode;

if (!existsSync(at("dist/index.html"))) execFileSync("node", [at("build.mjs")], { stdio: "inherit" });
await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });
await writeFile(`${out}/index.html`, (await readFile(at("index.html"), "utf8")).replace("<script ", '<script type="module" src="bridge.js"></script>\n    <script '));

const bundler = await context({
  ...page,
  entryPoints: { ...page.entryPoints, bridge: "web/bridge.ts" },
  outdir: out,
  sourcemap: true,
  logLevel: "warning",
  plugins: [...page.plugins, { name: "tell-the-page", setup: (build) => build.onEnd(showInterface) }],
});
await bundler.rebuild();
if (await buildCore()) await startCore();
else process.exit(1);
watchFor(["src", "web"].map(at), PAGE_DELAY, () => bundler.rebuild().catch(() => undefined));
watch(repository, watchFor(CORE.map((directory) => `${repository}/${directory}`), CORE_DELAY, rebuildCore));
await openPage(!options["no-open"]);
console.log("Enter: open the page again   l + Enter: print a link   Ctrl-C: stop, agents keep running");

createInterface({ input: process.stdin }).on("line", (line) => void openPage(line.trim() !== "l"));
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => void stop());

async function freePort() {
  for (let port = FIRST_PORT; port < FIRST_PORT + PORTS; port += 1) {
    const server = createServer();
    const isFree = await new Promise((resolve) => server.once("error", () => resolve(false)).listen(port, "127.0.0.1", () => resolve(true)));
    await new Promise((resolve) => server.close(resolve));
    if (isFree) return port;
  }
  throw new Error(`ports ${FIRST_PORT} to ${FIRST_PORT + PORTS - 1} are all in use`);
}

async function showInterface({ errors }) {
  if (errors.length > 0) {
    hasProblem = true;
    const [{ text, location }] = errors;
    return order({ page: { type: "problem", text: `The interface does not build: ${text}${location ? `\n${location.file}:${location.line}` : ""}` } });
  }
  if (hasProblem) order({ page: { type: "problem", text: null } });
  hasProblem = false;
  const changed = [];
  for (const name of ["app.js", "bridge.js", "app.css"]) {
    const mark = createHash("sha256").update(await readFile(`${out}/${name}`)).digest("hex");
    if (seen.get(name) !== mark) changed.push(name);
    seen.set(name, mark);
  }
  if (changed.length > 0) order({ page: { type: changed.every((name) => name === "app.css") ? "style" : "reload" } });
}

function order(message) {
  if (core?.stdin.writable) core.stdin.write(`${JSON.stringify(message)}\n`);
}

async function coreSources() {
  const nested = await Promise.all(CORE.map(async (directory) => (await readdir(`${repository}/${directory}`, { recursive: true })).map((name) => `${directory}/${name}`)));
  const files = ["Cargo.toml", "Cargo.lock", ...nested.flat().filter((name) => /\.(rs|json|toml)$/.test(name) && !GENERATED.test(name))].sort();
  const marks = await Promise.all(files.map((name) => stat(`${repository}/${name}`).then(({ mtimeMs, size }) => `${name} ${mtimeMs} ${size}`, () => `${name} gone`)));
  return marks.join("\n");
}

async function buildCore() {
  builtFrom = await coreSources();
  const build = spawn("cargo", ["build", "--locked", "-p", "flow-web"], { cwd: repository, stdio: ["ignore", "inherit", "inherit"] });
  return (await ended(build)) === 0;
}

async function startCore() {
  core = spawn(`${target}/debug/flow-web`, [out, String(port), folder], { detached: true, stdio: ["pipe", "pipe", "inherit"] });
  const started = core;
  started.stdin.on("error", () => undefined);
  order({ session });
  if (unusedCode) order({ code: unusedCode });
  const isReady = await Promise.race([new Promise((resolve) => createInterface({ input: started.stdout }).on("line", (line) => {
    if (line === "ready") resolve(true);
    if (line === "code used") unusedCode = undefined;
  })), ended(started).then(() => false)]);
  if (!isReady) throw new Error("FLOW did not start");
}

async function stopCore() {
  if (!core || core.exitCode !== null || core.signalCode !== null) return;
  const stopped = ended(core);
  core.stdin.end();
  await stopped;
}

function ended(child) {
  return new Promise((resolve) => child.once("error", () => resolve(1)).once("exit", (code) => resolve(code ?? 1)));
}

async function rebuildCore() {
  while ((await coreSources()) !== builtFrom) {
    order({ page: { type: "problem", text: "The core changed. Building it now." } });
    if (await buildCore()) {
      await stopCore();
      await startCore();
    } else order({ page: { type: "problem", text: "The core does not build. The page still runs the previous one; see the terminal." } });
  }
}

function watchFor(directories, delay, react) {
  let timer;
  let running = Promise.resolve();
  const note = () => {
    clearTimeout(timer);
    timer = setTimeout(() => (running = running.then(react)), delay);
  };
  for (const directory of directories) watch(directory, { recursive: true }, note);
  return note;
}

async function openPage(isOpened) {
  unusedCode = randomBytes(32).toString("hex");
  order({ code: unusedCode });
  const link = `http://127.0.0.1:${port}/#${unusedCode}`;
  if (!isOpened) return console.log(`Works once: ${link}`);
  const program = !options.tab && existsSync(CHROME) ? ["-na", CHROME, "--args", `--app=${link}`] : [link];
  spawn("open", program, { stdio: "inherit" });
  console.log(`Desk is open at http://127.0.0.1:${port}, showing ${folder}`);
}

async function stop() {
  if (isStopping) process.exit(1);
  isStopping = true;
  await stopCore();
  process.exit(0);
}
