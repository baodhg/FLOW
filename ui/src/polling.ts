import type { Clock } from "./pullWatch.ts";

export const pageClock: Clock = {
  now: Date.now,
  after: (wait, run) => {
    const timer = setTimeout(run, wait);
    return () => clearTimeout(timer);
  },
  isVisible: () => document.visibilityState === "visible",
  onVisible: (run) => {
    const listen = () => document.visibilityState === "visible" && run();
    document.addEventListener("visibilitychange", listen);
    return () => document.removeEventListener("visibilitychange", listen);
  },
};

interface Polling<T> {
  clock: Clock;
  read: () => Promise<T>;
  receive: (value: T) => void;
  fail: (reason: unknown) => void;
  nextDelay: (value?: T) => number;
}

export function pollWhileVisible<T>({ clock, read, receive, fail, nextDelay }: Polling<T>): () => void {
  let isStopped = false;
  let isDue = false;
  let cancel = () => {};
  const poll = async () => {
    isDue = !clock.isVisible();
    if (isDue) return;
    let value: T | undefined;
    try {
      value = await read();
      if (!isStopped) receive(value);
    } catch (reason) {
      if (!isStopped) fail(reason);
    }
    if (!isStopped) cancel = clock.after(nextDelay(value), () => void poll());
  };
  const ignore = clock.onVisible(() => {
    if (isDue) void poll();
  });
  void poll();
  return () => {
    isStopped = true;
    cancel();
    ignore();
  };
}

interface SlowRead {
  clock: Clock;
  read: () => Promise<void>;
  lateAfter: number;
  onLate: (isLate: boolean) => void;
}

export function oneAtATime({ clock, read, lateAfter, onLate }: SlowRead): { poll: () => void; refresh: () => Promise<void> } {
  let running: Promise<void> | undefined;
  let next: Promise<void> | undefined;
  const run = async () => {
    let isLate = false;
    const cancel = clock.after(lateAfter, () => {
      isLate = true;
      onLate(true);
    });
    try {
      await read();
    } finally {
      cancel();
      running = undefined;
      if (isLate) onLate(false);
    }
  };
  const start = () => (running = run());
  const startNext = () => {
    next = undefined;
    return start();
  };
  return {
    poll: () => {
      if (!running && !next) void start();
    },
    refresh: () => (running ? (next ??= running.then(startNext, startNext)) : (next ?? start())),
  };
}
