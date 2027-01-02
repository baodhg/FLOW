import { randomInt } from "node:crypto";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { CounterLedger, Total, kindOf, quantile } from "./ledger.ts";
import { openFileCount, pause, processes, until, type Process } from "./machine.ts";
import { STAND_IN_NAME, Trial, type Session, type Shown, type Web } from "./trial.ts";

const COUNTERS = 2;
const STAND_INS = 4;
const ANSWER_LIMIT = 180_000;
const REPLAY_LIMIT = 30_000;
const PULSE = 5_000;
const OPEN_SHARE = 0.7;
const FIRST_TOTAL = 1000;
const LAST_TOTAL = 9000;

type Sample = Record<"desk" | "hosts" | "sessions", { processes: number; kilobytes: number; seconds: number; files: number }>;

async function sampleOf(trial: Trial): Promise<Sample> {
  const { strays, hosts, sessions } = await trial.own();
  const weigh = async (list: Process[]) => ({
    processes: list.length,
    kilobytes: list.reduce((sum, { kilobytes }) => sum + kilobytes, 0),
    seconds: Math.round(list.reduce((sum, { seconds }) => sum + seconds, 0) * 100) / 100,
    files: await openFileCount(list.map(({ id }) => id)),
  });
  return { desk: await weigh(strays), hosts: await weigh(hosts), sessions: await weigh(sessions) };
}

class Run {
  readonly #trial: Trial;
  readonly #log: string;
  readonly #started = Date.now().toString(36);
  readonly #counters = new Map<string, CounterLedger>();
  readonly #totals = new Map<string, Total>();
  readonly #problems: string[] = [];
  readonly #openings: Record<string, number[]> = {};
  readonly #answers: number[] = [];
  readonly #samples: Sample[] = [];
  #kept: Process[] = [];
  #cycle = -1;
  #asleep = 0;
  #questions = 0;

  constructor(trial: Trial) {
    this.#trial = trial;
    this.#log = trial.at("log.jsonl");
  }

  #note(event: string, details: object = {}): void {
    appendFileSync(this.#log, `${JSON.stringify({ at: new Date().toISOString(), cycle: this.#cycle, event, ...details })}\n`);
  }

  #fail(problem: string): void {
    this.#problems.push(`cycle ${this.#cycle}: ${problem}`);
    this.#note("problem", { problem });
  }

  async begin(standIns: number): Promise<void> {
    const web = await this.#trial.openWeb();
    const names = (await web.sessions()).map(({ name }) => name);
    for (let index = names.filter((name) => name === "counter").length; index < COUNTERS; index += 1) await web.start("counter", `counter-${index}`);
    for (let index = names.filter((name) => name === STAND_IN_NAME).length; index < standIns; index += 1) await web.start(STAND_IN_NAME, `${STAND_IN_NAME}-${index}`);
    const sessions = await web.sessions();
    for (const { name, worktree } of sessions) {
      if (name === "counter") this.#counters.set(worktree, new CounterLedger());
      else this.#totals.set(worktree, new Total(randomInt(FIRST_TOTAL, LAST_TOTAL)));
    }
    const { hosts, sessions: children } = await this.#trial.own();
    const firsts = new Set(hosts.map(({ id }) => id));
    this.#kept = [...hosts, ...children.filter(({ parent }) => firsts.has(parent))];
    this.#note("begin", { sessions: sessions.map(({ name, worktree }) => ({ name, worktree })), kept: this.#kept.map(({ id, started }) => ({ id, started })) });
    await web.stop(false);
    await this.#trial.noStrays();
  }

  async cycle(cycle: number, period: number, isAsking: boolean): Promise<void> {
    this.#cycle = cycle;
    const kind = kindOf(cycle);
    const begun = Date.now();
    const rest = () => pause(Math.max(0, begun + period * OPEN_SHARE - Date.now()));
    try {
      if (kind === "app" || kind === "app-killed") await this.#useApp(kind === "app-killed", rest);
      else {
        if (kind === "takeover") await this.#holdWithApp();
        const web = await this.#opened(kind === "takeover" ? "takeover" : "web", () => this.#trial.openWeb());
        try {
          await this.#use(web, isAsking, rest);
        } finally {
          await web.stop(kind === "web-killed");
        }
      }
    } catch (error) {
      this.#fail(String(error));
    }
    await this.#trial.noStrays().catch(async () => this.#fail(`left behind: ${(await this.#trial.own()).strays.map(({ id, command }) => `${id} ${command.slice(0, 120)}`).join("; ")}`));
    await this.#checkKept();
    this.#note("end", { kind, milliseconds: Date.now() - begun });
    await pause(Math.max(0, begun + period - Date.now()));
  }

  async #useApp(isKilled: boolean, rest: () => Promise<unknown>): Promise<void> {
    const app = await this.#opened("app", () => this.#trial.openApp());
    try {
      await rest();
      await this.#measure();
    } finally {
      await (isKilled ? this.#trial.killApp(app) : this.#trial.quitApp(app));
    }
  }

  async #holdWithApp(): Promise<void> {
    const app = await this.#opened("app", () => this.#trial.openApp());
    try {
      const second = await this.#trial.openWeb();
      const taken = (await second.sessions()).length;
      await second.stop(false);
      if (taken) this.#fail(`a second Desk took ${taken} sessions from the one that holds them`);
    } finally {
      await this.#trial.killApp(app);
    }
  }

  async #opened<Desk>(kind: string, open: () => Promise<Desk>): Promise<Desk> {
    const begun = Date.now();
    const desk = await open();
    const milliseconds = Date.now() - begun;
    (this.#openings[kind] ??= []).push(milliseconds);
    this.#note("opened", { kind, milliseconds });
    return desk;
  }

  async #use(web: Web, isAsking: boolean, rest: () => Promise<unknown>): Promise<void> {
    const sessions = await web.sessions();
    const wanted = this.#counters.size + this.#totals.size;
    if (sessions.length !== wanted) this.#fail(`${sessions.length} sessions are listed, not ${wanted}`);
    const shown = new Map<Session, Shown>();
    for (const session of sessions) shown.set(session, await web.show(session.id));
    const mark = `mark-${this.#started}-${this.#cycle}`;
    for (const [{ id, worktree, name }, view] of shown) {
      const ledger = this.#counters.get(worktree);
      if (!ledger) continue;
      await until(`the kept output of ${name}`, REPLAY_LIMIT, async () => view.output.includes(`n=${ledger.last + 1};`));
      await web.page.call("write_terminal", { id, input: `${ledger.send(mark)}\n` });
    }
    if (isAsking) await Promise.all([...shown].map(([session, view]) => this.#ask(web, session, view)));
    await rest();
    await this.#measure();
    for (const [{ worktree, name }, view] of shown) {
      if (view.exited) this.#fail(`${name} in ${worktree} ended`);
      if (view.discarded) this.#note("discarded", { name, worktree, bytes: view.discarded });
      const ledger = this.#counters.get(worktree);
      if (ledger) for (const problem of [...(view.discarded ? [`${view.discarded} bytes were dropped`] : []), ...ledger.check(view.output)]) this.#fail(`${worktree}: ${problem}`);
    }
    if (web.problems.length) this.#note("stderr", { lines: web.problems });
  }

  async #ask(web: Web, session: Session, view: Shown): Promise<void> {
    const { name, worktree } = session;
    const total = this.#totals.get(worktree);
    if (!total) return;
    const question = total.ask((this.#cycle % 9) + 1);
    const begun = Date.now();
    this.#questions += 1;
    try {
      await web.say(session, question);
      await until(`${name} to answer ${total.expected}`, ANSWER_LIMIT, async () => total.isAnswered(view.screen.text()));
      this.#answers.push(Date.now() - begun);
      this.#note("answered", { name, worktree, expected: total.expected, milliseconds: Date.now() - begun });
    } catch (error) {
      this.#fail(`${worktree}: ${error}`);
    }
  }

  async #measure(): Promise<void> {
    const sample = await sampleOf(this.#trial);
    this.#samples.push(sample);
    this.#note("sample", sample);
  }

  async #checkKept(): Promise<void> {
    const { hosts, sessions } = await this.#trial.own();
    const now = new Map([...hosts, ...sessions].map((process) => [process.id, process.started]));
    for (const { id, started, command } of this.#kept) if (now.get(id) !== started) this.#fail(`process ${id} did not survive: ${command.slice(0, 120)}`);
  }

  async finish(): Promise<void> {
    const { hosts, sessions } = await this.#trial.own();
    const before = new Set([...hosts, ...sessions].map(({ id, started }) => `${id} ${started}`));
    const web = await this.#trial.openWeb();
    for (const { id } of await web.sessions()) await web.page.call("stop_agent_session", { id });
    await web.stop(false);
    const left = async () => (await processes()).filter(({ id, started, command }) => before.has(`${id} ${started}`) || command.startsWith(this.#trial.root));
    await until("every session process to end", REPLAY_LIMIT, async () => !(await left()).length).catch(async () => this.#fail(`still running: ${(await left()).map(({ id, command }) => `${id} ${command.slice(0, 120)}`).join("; ")}`));
  }

  watchSleep(): () => void {
    let last = Date.now();
    const timer = setInterval(() => {
      const gap = Date.now() - last - PULSE;
      if (gap > PULSE) {
        this.#asleep += gap;
        this.#note("gap", { milliseconds: gap });
      }
      last = Date.now();
    }, PULSE);
    return () => clearInterval(timer);
  }

  report(begun: number, wanted: number): boolean {
    const spread = (values: number[]) => ({ count: values.length, median: quantile(values, 0.5), slowest: quantile(values, 1) });
    const done = this.#cycle + 1;
    const report = {
      hours: (Date.now() - begun) / 3_600_000,
      unaccounted_minutes: this.#asleep / 60_000,
      cycles: { wanted, done },
      openings: Object.fromEntries(Object.entries(this.#openings).map(([kind, values]) => [kind, spread(values)])),
      answers: { asked: this.#questions, ...spread(this.#answers) },
      counted: [...this.#counters.values()].map(({ last }) => last),
      first_sample: this.#samples[0],
      last_sample: this.#samples.at(-1),
      problems: this.#problems,
    };
    writeFileSync(this.#trial.at("report.json"), `${JSON.stringify(report, null, 2)}\n`);
    return done === wanted && !this.#problems.length;
  }
}

async function main([command, root, ...rest]: string[]): Promise<void> {
  if (!root) throw new Error("name the command and the trial folder");
  const trial = new Trial(root);
  if (command === "prepare") {
    const [app, web, ...links] = rest;
    if (!app || !web) throw new Error("name the FLOW app and the flow-web program");
    return trial.prepare(app, web, links);
  }
  if (command === "app") return void console.log(await trial.openApp());
  if (command !== "run") throw new Error("the command is prepare, app or run");
  const [hours, cycles, questions, standIns] = rest.map(Number);
  if (!hours || !cycles || questions === undefined) throw new Error("name the hours, the cycles and the questions");
  const run = new Run(trial);
  const begun = Date.now();
  const stopWatching = run.watchSleep();
  const every = Math.max(1, Math.floor(cycles / questions));
  await run.begin(standIns ? STAND_INS : 0);
  let owed = false;
  for (let cycle = 0; cycle < cycles; cycle += 1) {
    owed ||= cycle % every === 0;
    const isAsking = owed && !kindOf(cycle).startsWith("app");
    await run.cycle(cycle, (hours * 3_600_000) / cycles, isAsking);
    if (isAsking) owed = false;
    run.report(begun, cycles);
  }
  await run.finish();
  stopWatching();
  process.exitCode = run.report(begun, cycles) ? 0 : 1;
  console.log(readFileSync(trial.at("report.json"), "utf8"));
}

await main(process.argv.slice(2));
