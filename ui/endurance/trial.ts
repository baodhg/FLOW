import { execFile, execFileSync, spawn, type ChildProcess } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { homedir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";
import { connectedHosts, descendants, processes, until, type Process } from "./machine.ts";
import { pastedText } from "../src/agentText.ts";
import { CorePage } from "./page.ts";
import { COLUMNS, ROWS, Screen } from "./screen.ts";

const execute = promisify(execFile);
const START_LIMIT = 60_000;
const STOP_LIMIT = 30_000;
const COUNTER = `(n=0; while :; do n=$((n+1)); echo "n=$n;"; sleep 1; done) & while IFS= read -r line; do echo "got <$line>"; done`;
const STAND_IN = `t=0; while IFS= read -r line; do for n in $(printf %s "$line" | tr -cs 0-9 " "); do t=$((t+n)); done; echo "TOTAL=$t"; done`;
export const STAND_IN_NAME = "stand-in";
const HOST = /--flow-session-host|\/flow-agents/;

export class Trial {
  readonly root: string;
  constructor(root: string) {
    this.root = root;
  }

  at = (path: string) => join(this.root, path);

  prepare(app: string, web: string, links: string[]): void {
    if (existsSync(this.root)) throw new Error(`${this.root} already exists`);
    for (const folder of ["home/Library/Application Support/FLOW", "repo", "worktrees", "page", "bin"]) mkdirSync(this.at(folder), { recursive: true });
    for (const link of links) {
      mkdirSync(join(this.at("home"), link, ".."), { recursive: true });
      symlinkSync(join(homedir(), link), join(this.at("home"), link));
    }
    writeFileSync(this.at("home/.gitconfig"), "[user]\n name = Tester\n email = tester@example.invalid\n[init]\n defaultBranch = main\n[commit]\n gpgsign = false\n");
    writeFileSync(this.at("repo/readme.md"), "A sample repository for a long trial of FLOW.\n");
    const git = (...args: string[]) => execFileSync("git", args, { cwd: this.at("repo"), env: this.#environment() });
    git("init", "-q");
    git("add", ".");
    git("commit", "-qm", "start");
    const agent = (name: string, script: string) => ({ name, program: "/bin/sh", arguments: ["-c", script], provider: "Example", enabled: true });
    writeFileSync(this.at("home/Library/Application Support/FLOW/settings.json"), JSON.stringify({ worktree_directory: this.at("worktrees"), agents: [agent("counter", COUNTER), agent(STAND_IN_NAME, STAND_IN)], update_checks: false, pull_watch: false, connection_checks: false }));
    execFileSync("/bin/cp", ["-Rc", app, this.at("bin/FLOW.app")]);
    execFileSync("/bin/cp", ["-c", web, this.at("bin/flow-web")]);
  }

  #environment(): NodeJS.ProcessEnv {
    const kept = Object.fromEntries(["PATH", "USER", "LOGNAME", "SHELL", "TMPDIR"].map((name) => [name, process.env[name]]));
    return { ...kept, LANG: "en_US.UTF-8", HOME: this.at("home"), GIT_CONFIG_NOSYSTEM: "1" };
  }

  async own(): Promise<{ desks: Process[]; hosts: Process[]; sessions: Process[]; strays: Process[] }> {
    const all = await processes();
    const roots = all.filter(({ command }) => command.startsWith(this.root));
    const hosts = roots.filter(({ command }) => HOST.test(command));
    const desks = roots.filter((process) => !hosts.includes(process));
    const sessions = descendants(all, hosts).filter((process) => !hosts.includes(process));
    const known = new Set([...hosts, ...sessions].map(({ id }) => id));
    const strays = descendants(all, roots).filter(({ id }) => !known.has(id));
    return { desks, hosts, sessions, strays };
  }

  async openWeb(): Promise<Web> {
    const port = await freePort();
    const session = randomBytes(32).toString("hex");
    const child = spawn(this.at("bin/flow-web"), [this.at("page"), String(port), this.at("repo")], { stdio: ["pipe", "pipe", "pipe"], env: this.#environment() });
    const problems: string[] = [];
    createInterface({ input: child.stderr }).on("line", (line) => problems.push(line));
    child.stdin.on("error", () => undefined);
    child.stdin.write(`${JSON.stringify({ session })}\n`);
    await new Promise<void>((resolve, reject) => {
      createInterface({ input: child.stdout }).on("line", (line) => line === "ready" && resolve());
      child.once("exit", (code) => reject(new Error(`the web core stopped with ${code}: ${problems.join(" ")}`)));
      child.once("error", reject);
    });
    const web = new Web(child, await CorePage.open(port, session), problems);
    if (!(await web.page.call("current_folder"))) throw new Error("the web core has no open folder");
    return web;
  }

  async openApp(): Promise<number> {
    const environment = Object.entries(this.#environment()).flatMap(([name, value]) => (value === undefined ? [] : ["--env", `${name}=${value}`]));
    await execute("/usr/bin/open", ["-g", "-n", ...environment, this.at("bin/FLOW.app"), "--args", this.at("repo")], { env: this.#environment() });
    const program = this.at("bin/FLOW.app/Contents/MacOS/");
    const { id } = await until("the app to start", START_LIMIT, async () => (await processes()).find(({ command }) => command.startsWith(program)));
    try {
      await until("the app to take every session", START_LIMIT, async () => {
        const { hosts } = await this.own();
        return (await connectedHosts(id, hosts.map((host) => host.id))) === hosts.length;
      });
      return id;
    } catch (error) {
      await this.killApp(id);
      throw error;
    }
  }

  async quitApp(id: number): Promise<void> {
    const { stdout } = await execute("/usr/bin/osascript", ["-l", "JavaScript", "-e", `ObjC.import("AppKit"); $.NSRunningApplication.runningApplicationWithProcessIdentifier(${id}).terminate`]);
    if (stdout.trim() !== "true") throw new Error("the app did not take the request to quit");
    await this.gone(id);
  }

  async killApp(id: number): Promise<void> {
    process.kill(id, "SIGKILL");
    await this.gone(id);
  }

  gone(id: number): Promise<true> {
    return until(`process ${id} to end`, STOP_LIMIT, async () => !(await processes()).some((process) => process.id === id));
  }

  noStrays(): Promise<true> {
    return until("every Desk process to end", STOP_LIMIT, async () => (await this.own()).strays.length === 0);
  }
}

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

export interface Session {
  id: number;
  name: string;
  worktree: string;
  state: string;
}

export class Shown {
  readonly screen = new Screen();
  output = "";
  discarded = 0;
  exited = false;
}

export class Web {
  readonly page: CorePage;
  readonly problems: string[];
  readonly #child: ChildProcess;

  constructor(child: ChildProcess, page: CorePage, problems: string[]) {
    this.#child = child;
    this.page = page;
    this.problems = problems;
  }

  get id(): number {
    return this.#child.pid!;
  }

  sessions = () => this.page.call<Session[]>("list_agent_sessions");

  start(agent: string, name: string): Promise<Session> {
    return this.page.call("create_agent_session", { worktree: "", agent, place: { kind: "new_worktree", name, base: "main" }, run_setup: false, codex_stdio: false });
  }

  async show(id: number): Promise<Shown> {
    const shown = new Shown();
    const decoder = new TextDecoder();
    const output = this.page.channel((message) => {
      if (message instanceof Uint8Array) {
        shown.screen.write(message);
        shown.output += decoder.decode(message, { stream: true });
        void this.page.call("acknowledge_terminal", { id, bytes: message.length }).catch(() => undefined);
      } else if (message.kind === "discarded") shown.discarded = message.bytes;
      else if (message.kind === "exited") shown.exited = true;
    });
    await this.page.call("attach_agent", { id, output });
    await this.page.call("resize_terminal", { id, rows: ROWS, columns: COLUMNS });
    return shown;
  }

  async say({ id, name }: Session, text: string): Promise<void> {
    const input = name === STAND_IN_NAME ? text : pastedText(text);
    await this.page.call("paste_terminal", { id, input });
    await this.page.call("write_terminal", { id, input: "\r" });
  }

  async stop(isKilled: boolean): Promise<void> {
    if (this.#child.exitCode !== null || this.#child.signalCode !== null) throw new Error(`the web core had already stopped: ${this.problems.join(" ")}`);
    const ended = new Promise<void>((resolve) => this.#child.once("exit", () => resolve()));
    if (isKilled) this.#child.kill("SIGKILL");
    else this.#child.stdin!.end();
    const late = setTimeout(() => this.#child.kill("SIGKILL"), STOP_LIMIT);
    await ended;
    clearTimeout(late);
    this.page.close();
    if (!isKilled && this.#child.signalCode) throw new Error(`the web core did not stop within ${STOP_LIMIT} ms`);
  }
}
