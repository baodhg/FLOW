interface StoreParts {
  read: () => Promise<Record<string, unknown>>;
  save: (name: string, value: unknown) => Promise<unknown>;
  pauseMs?: number;
}

const PAUSE_MS = 400;

export class InterfaceStore {
  failure: unknown;
  private values: Record<string, unknown> = {};
  private canSave = false;
  private readonly waiting = new Map<string, unknown>();
  private readonly watchers = new Set<() => void>();
  private readonly parts: StoreParts;
  private timer: ReturnType<typeof setTimeout> | undefined;
  private turn = 0;

  constructor(parts: StoreParts) {
    this.parts = parts;
  }

  async load(): Promise<void> {
    try {
      this.values = { ...(await this.parts.read()), ...this.values };
      this.canSave = true;
    } catch (reason) {
      this.failure = reason;
    }
    this.announce();
  }

  raw = (name: string): unknown => this.values[name];

  value<T>(name: string, initial: T, isValid: (value: unknown) => value is T): T {
    const value = this.values[name];
    return isValid(value) ? value : initial;
  }

  change<T>(name: string, value: T, initial: T): void {
    this.values = { ...this.values, [name]: value };
    this.waiting.set(name, JSON.stringify(value) === JSON.stringify(initial) ? null : value);
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.flush(), this.parts.pauseMs ?? PAUSE_MS);
    this.announce();
  }

  watch = (notify: () => void) => {
    this.watchers.add(notify);
    return () => void this.watchers.delete(notify);
  };

  snapshot = () => this.turn;

  flush = async (): Promise<void> => {
    clearTimeout(this.timer);
    if (!this.canSave) return;
    const changes = [...this.waiting];
    this.waiting.clear();
    if (changes.length === 0) return;
    let failure: unknown;
    for (const [name, value] of changes) {
      try {
        await this.parts.save(name, value);
      } catch (reason) {
        failure = reason;
      }
    }
    if (this.failure === failure) return;
    this.failure = failure;
    this.announce();
  };

  private announce() {
    this.turn += 1;
    for (const notify of this.watchers) notify();
  }
}
