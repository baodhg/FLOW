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
