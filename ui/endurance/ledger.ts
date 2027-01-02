const ESCAPES = /\u001b(?:\[[0-?]*[ -/]*[@-~]|\][^\u0007\u001b]*(?:\u0007|\u001b\\)|[PX^_][^\u001b]*\u001b\\|[ -/]*[0-~])/g;

export const plain = (text: string) => text.replace(ESCAPES, "");

export class CounterLedger {
  #last = 0;
  readonly #sent = new Set<string>();

  get last(): number {
    return this.#last;
  }

  send(mark: string): string {
    this.#sent.add(mark);
    return mark;
  }

  check(output: string): string[] {
    const counted = [...output.matchAll(/n=(\d+);/g)].map(([, number]) => Number(number));
    const problems = counted.flatMap((number, at) => (number === at + 1 ? [] : [`line ${at + 1} holds ${number}`])).slice(0, 3);
    if (counted.length < this.#last) problems.push(`${counted.length} lines are left of ${this.#last}`);
    this.#last = Math.max(this.#last, counted.length);
    for (const mark of this.#sent) {
      const times = output.split(`got <${mark}>`).length - 1;
      if (times !== 1) problems.push(`the input ${mark} arrived ${times} times`);
    }
    return problems;
  }
}

export class Total {
  #total: number;
  readonly #start: number;
  #asked = 0;

  constructor(start = 0) {
    this.#start = start;
    this.#total = start;
  }

  get expected(): string {
    return `TOTAL=${this.#total}`;
  }

  ask(amount: number): string {
    const start = this.#asked === 0 ? `Keep a running total that starts at ${this.#start}. Do not use tools and do not read files. ` : "";
    this.#asked += 1;
    this.#total += amount;
    return `${start}Add ${amount} to the running total. Answer with one line: the word TOTAL, an equals sign and the new total.`;
  }

  isAnswered(output: string): boolean {
    return new RegExp(`${this.expected}(?!\\d)`).test(plain(output).replace(/\s+/g, ""));
  }
}

export type CycleKind = "web" | "web-killed" | "app" | "app-killed" | "takeover";

const KINDS: CycleKind[] = ["web", "app", "web-killed", "app-killed", "takeover"];

export const kindOf = (cycle: number): CycleKind => KINDS[cycle % KINDS.length]!;

export function quantile(values: number[], share: number): number | undefined {
  const sorted = [...values].sort((one, other) => one - other);
  return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))];
}
