import assert from "node:assert/strict";
import test from "node:test";
import { oneAtATime, pollWhileVisible } from "./polling.ts";

const settle = () => new Promise((resolve) => setImmediate(resolve));

function page(isVisible: boolean) {
  const waiting = new Map<() => void, number>();
  const listeners = new Set<() => void>();
  return {
    waiting,
    listeners,
    show: (next: boolean) => {
      isVisible = next;
      if (isVisible) listeners.forEach((listener) => listener());
    },
    pass: async () => {
      const due = [...waiting.keys()];
      waiting.clear();
      due.forEach((run) => run());
      await settle();
    },
    clock: {
      now: () => 0,
      after: (wait: number, run: () => void) => {
        waiting.set(run, wait);
        return () => void waiting.delete(run);
      },
      isVisible: () => isVisible,
      onVisible: (run: () => void) => {
        listeners.add(run);
        return () => void listeners.delete(run);
      },
    },
  };
}

test("ngừng hỏi khi trang bị che và hỏi lại ngay khi trang hiện ra", async () => {
  const shown = page(true);
  let reads = 0;
  const values: number[] = [];
  const stop = pollWhileVisible({ clock: shown.clock, read: async () => ++reads, receive: (value) => values.push(value), fail: assert.fail, nextDelay: (value) => value! * 1000 });
  await settle();
  assert.deepEqual([...shown.waiting.values()], [1000]);
  await shown.pass();
  assert.equal(reads, 2);
  shown.show(false);
  await shown.pass();
  assert.equal(reads, 2);
  assert.equal(shown.waiting.size, 0);
  shown.show(true);
  await settle();
  assert.deepEqual(values, [1, 2, 3]);
  assert.deepEqual([...shown.waiting.values()], [3000]);
  stop();
  assert.equal(shown.waiting.size + shown.listeners.size, 0);
});

test("mở ra lúc đang bị che thì đợi tới khi hiện mới hỏi", async () => {
  const shown = page(false);
  let reads = 0;
  const stop = pollWhileVisible({ clock: shown.clock, read: async () => ++reads, receive: () => {}, fail: assert.fail, nextDelay: () => 1 });
  await settle();
  assert.equal(reads, 0);
  shown.show(true);
  await settle();
  assert.equal(reads, 1);
  stop();
});

test("che rồi hiện lại khi chưa tới lượt hoặc chưa có trả lời thì không hỏi chồng", async () => {
  const shown = page(true);
  let reads = 0;
  let answer = (_: number) => {};
  const stop = pollWhileVisible({ clock: shown.clock, read: () => { reads += 1; return new Promise<number>((resolve) => { answer = resolve; }); }, receive: () => {}, fail: assert.fail, nextDelay: () => 1 });
  shown.show(false);
  shown.show(true);
  await settle();
  assert.equal(reads, 1);
  answer(1);
  await settle();
  shown.show(false);
  shown.show(true);
  assert.equal(reads, 1);
  assert.equal(shown.waiting.size, 1);
  stop();
});

test("lỗi được báo, lượt sau vẫn hỏi, và dừng rồi thì câu trả lời muộn bị bỏ", async () => {
  const shown = page(true);
  const errors: unknown[] = [];
  let answer = (_: number) => {};
  let isBroken = true;
  const read = () => isBroken ? Promise.reject(new Error("busy")) : new Promise<number>((resolve) => { answer = resolve; });
  const stop = pollWhileVisible({ clock: shown.clock, read, receive: assert.fail, fail: (reason) => errors.push(reason), nextDelay: () => 1 });
  await settle();
  assert.equal(errors.length, 1);
  isBroken = false;
  await shown.pass();
  stop();
  answer(1);
  await settle();
  assert.equal(shown.waiting.size, 0);
});

test("chưa có trả lời thì các nhịp sau không hỏi chồng, và báo trễ cho tới khi có trả lời", async () => {
  const shown = page(true);
  let reads = 0;
  let answer = () => {};
  const late: boolean[] = [];
  const reader = oneAtATime({ clock: shown.clock, read: () => { reads += 1; return new Promise<void>((resolve) => { answer = resolve; }); }, lateAfter: 5000, onLate: (isLate) => late.push(isLate) });
  for (let tick = 0; tick < 100; tick += 1) reader.poll();
  assert.equal(reads, 1);
  assert.deepEqual([...shown.waiting.values()], [5000]);
  await shown.pass();
  assert.deepEqual(late, [true]);
  answer();
  await settle();
  assert.deepEqual(late, [true, false]);
  reader.poll();
  assert.equal(reads, 2);
  answer();
  await settle();
  assert.deepEqual(late, [true, false]);
  assert.equal(shown.waiting.size, 0);
});

test("yêu cầu đọc lại giữa lúc đang đọc thì chờ thêm đúng một lượt mới hơn", async () => {
  const shown = page(true);
  let reads = 0;
  const answers: (() => void)[] = [];
  const reader = oneAtATime({ clock: shown.clock, read: () => { reads += 1; return new Promise<void>((resolve) => answers.push(resolve)); }, lateAfter: 5000, onLate: () => {} });
  reader.poll();
  let isFresh = false;
  const both = Promise.all([reader.refresh(), reader.refresh()]).then(() => { isFresh = true; });
  answers[0]!();
  await settle();
  assert.equal(reads, 2);
  assert.equal(isFresh, false);
  answers[1]!();
  await both;
  assert.equal(reads, 2);
});
