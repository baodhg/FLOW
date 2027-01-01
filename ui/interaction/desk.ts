import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { dirname } from "node:path";
import { createInterface } from "node:readline";
import { build } from "esbuild";
import { webPage } from "../bundle.mjs";
import { Chrome } from "./chrome.ts";

const REPOSITORY = new URL("../..", import.meta.url).pathname.replace(/\/$/, "");
const AGENT = `printf 'ready %s\\n' "$PWD"; while IFS= read -r line; do printf 'got <%s>\\n' "$line"; done`;
const REAL_AGENTS = ["claude", "codex", "opencode", "agy"];
const SETTINGS = "home/Library/Application Support/FLOW/settings.json";
const ENDING = 10_000;

let core: string | undefined;

function coreProgram(): string {
  if (core) return core;
  const options = { cwd: REPOSITORY, encoding: "utf8" } as const;
  execFileSync("cargo", ["build", "--locked", "-p", "flow-web"], { ...options, stdio: ["ignore", "ignore", "inherit"] });
  const { target_directory: target } = JSON.parse(execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], options));
  return (core = `${target}/debug/flow-web`);
}

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

export class Desk {
  readonly root = realpathSync(mkdtempSync("/tmp/flow-ui-"));
  readonly #session = randomBytes(32).toString("hex");
  #port = 0;
  #core: ChildProcess | undefined;
  #chrome: Chrome | undefined;

  static async open(before?: string): Promise<Desk> {
    const desk = new Desk();
    try {
      await desk.#prepare();
      await desk.startCore();
      const code = randomBytes(32).toString("hex");
      desk.#order({ code });
      desk.#chrome = await Chrome.open(`http://127.0.0.1:${desk.#port}/#${code}`, before);
      await desk.chrome.until("the worktrees", `document.body.innerText.includes("first")`);
      return desk;
    } catch (error) {
      await desk.close();
      throw error;
    }
  }

  get chrome(): Chrome {
    return this.#chrome!;
  }

  at(path: string): string {
    return `${this.root}/${path}`;
  }

  git(tree: string, ...args: string[]): string {
    return execFileSync("git", args, { cwd: this.at(tree), encoding: "utf8", env: this.#environment() }).trim();
  }

  write(path: string, text: string): void {
    mkdirSync(dirname(this.at(path)), { recursive: true });
    writeFileSync(this.at(path), text);
  }

  read(path: string): string {
    return readFileSync(this.at(path), "utf8");
  }

  async saved(text: string): Promise<void> {
    const end = Date.now() + ENDING;
    while (!JSON.stringify(JSON.parse(this.read(SETTINGS))).includes(text)) {
      if (Date.now() > end) throw new Error(`${text} was not saved`);
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  }

  #environment(): NodeJS.ProcessEnv {
    return { ...process.env, HOME: this.at("home"), GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: this.at("home/.gitconfig") };
  }

  async #prepare(): Promise<void> {
    this.write("home/.gitconfig", "[user]\n name = Tester\n email = tester@example.invalid\n[init]\n defaultBranch = main\n[commit]\n gpgsign = false\n");
    this.write("repo/readme.md", "one\n");
    this.git("repo", "init", "-q");
    this.git("repo", "add", ".");
    this.git("repo", "commit", "-qm", "start");
    mkdirSync(this.at("worktrees"));
    for (const name of ["first", "second"]) this.git("repo", "worktree", "add", "-q", "-b", name, this.at(`worktrees/${name}`));
    const agent = (name: string) => ({ name, program: "/bin/sh", arguments: ["-c", AGENT], provider: "Example", enabled: true });
    this.write(SETTINGS, JSON.stringify({ worktree_directory: this.at("worktrees"), agents: [agent("alpha"), agent("beta"), ...REAL_AGENTS.map((name) => ({ name, program: name, arguments: [], provider: "Example", enabled: false }))], update_checks: false, pull_watch: false, connection_checks: false }));
    await build(await webPage(this.at("page")));
    this.#port = await freePort();
  }

  async startCore(): Promise<void> {
    const started = spawn(coreProgram(), [this.at("page"), String(this.#port), this.at("repo")], { stdio: ["pipe", "pipe", "pipe"], env: this.#environment() });
    this.#core = started;
    let problem = "";
    started.stderr!.on("data", (data) => (problem += data));
    started.stdin!.on("error", () => undefined);
    this.#order({ session: this.#session });
    await new Promise<void>((resolve, reject) => {
      createInterface({ input: started.stdout! }).on("line", (line) => line === "ready" && resolve());
      started.once("exit", (code) => reject(new Error(`FLOW stopped with ${code}\n${problem}`)));
      started.once("error", reject);
    });
  }

  async stopCore(): Promise<void> {
    const core = this.#core;
    if (!core || core.exitCode !== null || core.signalCode !== null) return;
    const ended = new Promise((resolve) => core.once("exit", resolve));
    core.stdin!.end();
    const late = setTimeout(() => core.kill("SIGKILL"), ENDING);
    await ended;
    clearTimeout(late);
  }

  #order(order: object): void {
    this.#core!.stdin!.write(`${JSON.stringify(order)}\n`);
  }

  processes(): { id: number; command: string }[] {
    const listed = execFileSync("/bin/ps", ["-axo", "pid=,command="], { encoding: "utf8" });
    return listed.split("\n").filter((line) => line.includes(this.root)).map((line) => ({ id: Number.parseInt(line, 10), command: line.trim().replace(/^\d+\s+/, "") }));
  }

  async close(): Promise<void> {
    await this.#chrome?.close();
    await this.stopCore();
    rmSync(this.root, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  }
}
