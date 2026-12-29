import assert from "node:assert/strict";
import { test } from "node:test";
import type { CommitCheck, PullRequest, PullRequests } from "./core.ts";
import { createWatches, isUnsettled, readMissingChecks } from "./pullWatch.ts";
import type { Clock } from "./pullWatch.ts";

function fakeClock() {
  let now = 0;
  let isVisible = true;
  let next = 0;
  const timers = new Map<number, { at: number; run: () => void }>();
  const shown = new Set<() => void>();
  const settle = async () => { for (let turn = 0; turn < 8; turn++) await Promise.resolve(); };
  const clock: Clock = {
    now: () => now,
    after: (wait, run) => {
      const id = next++;
      timers.set(id, { at: now + wait, run });
      return () => void timers.delete(id);
    },
    isVisible: () => isVisible,
    onVisible: (run) => {
      shown.add(run);
      return () => void shown.delete(run);
    },
  };
  return {
    clock, timers, shown, settle,
    pass: async (wait: number) => {
      await settle();
      now += wait;
      for (const [id, timer] of [...timers]) if (timer.at <= now) { timers.delete(id); timer.run(); }
      await settle();
    },
    show: async (value: boolean) => {
      isVisible = value;
      if (value) for (const run of [...shown]) run();
      await settle();
    },
  };
}

test("đọc ngay, đang chạy thì giãn 30 s, 60 s, 120 s, xong thì ngừng", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let calls = 0;
  let answer = "running";
  watches.watch("a", "1", async () => { calls++; return answer; }, (value) => value === "running", () => undefined);
  await time.settle();
  assert.equal(calls, 1);
  for (const [wait, expected] of [[29_999, 1], [1, 2], [59_999, 2], [1, 3], [119_999, 3], [1, 4], [120_000, 5]]) {
    await time.pass(wait!);
    assert.equal(calls, expected);
  }
  answer = "passed";
  await time.pass(120_000);
  assert.equal(calls, 6);
  assert.equal(time.timers.size, 0);
  assert.equal(watches.of("a").value, "passed");
});

test("hai chỗ cùng xem một nhánh chỉ đọc một lần, bỏ hết thì ngừng", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let calls = 0;
  const read = async () => { calls++; return "running"; };
  const stops = [1, 2].map(() => watches.watch("a", "1", read, () => true, () => undefined));
  await time.settle();
  assert.equal(calls, 1);
  stops[0]!();
  await time.pass(30_000);
  assert.equal(calls, 2);
  stops[1]!();
  await time.pass(600_000);
  assert.equal(calls, 2);
  assert.deepEqual([time.timers.size, time.shown.size], [0, 0]);
});

test("cửa sổ ẩn thì không đọc, hiện lại thì đọc khi bản đang giữ đã cũ", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let calls = 0;
  watches.watch("a", "1", async () => { calls++; return "passed"; }, () => false, () => undefined);
  await time.pass(60_000);
  await time.show(true);
  assert.equal(calls, 1);
  await time.show(false);
  await time.pass(600_000);
  assert.equal(calls, 1);
  await time.show(true);
  assert.equal(calls, 2);
});

test("ẩn khi đang chờ lượt thì lượt đó đợi tới lúc hiện", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let calls = 0;
  watches.watch("a", "1", async () => { calls++; return "running"; }, () => true, () => undefined);
  await time.settle();
  await time.show(false);
  await time.pass(30_000);
  assert.equal(calls, 1);
  await time.show(true);
  assert.equal(calls, 2);
});

test("lỗi thì nêu nguyên nhân, giữ bản cũ và không tự thử lại liên tục", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let isBroken = false;
  let calls = 0;
  watches.watch("a", "1", async () => { calls++; if (isBroken) throw new Error("gh chưa đăng nhập"); return "running"; }, () => true, () => undefined);
  await time.settle();
  isBroken = true;
  await time.pass(30_000);
  assert.deepEqual(watches.of("a"), { value: "running", failure: new Error("gh chưa đăng nhập") });
  await time.pass(600_000);
  assert.equal(calls, 2);
});

test("nhánh có commit mới thì đọc lại, câu trả lời của lượt cũ bị bỏ", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  const answers: ((value: string) => void)[] = [];
  const read = () => new Promise<string>((resolve) => answers.push(resolve));
  const stop = watches.watch("a", "1", read, () => false, () => undefined);
  stop();
  watches.watch("a", "2", read, () => false, () => undefined);
  assert.equal(answers.length, 2);
  answers[1]!("mới");
  await time.settle();
  answers[0]!("cũ");
  await time.settle();
  assert.equal(watches.of("a").value, "mới");
  watches.put("a", "vừa merge");
  assert.equal(watches.of("a").value, "vừa merge");
});

test("đổi công tắc thì quên hết và đọc lại nhánh đang xem", async () => {
  const time = fakeClock();
  const watches = createWatches<string | null>(time.clock);
  let answer: string | null = "running";
  watches.watch("a", "1", async () => answer, (value) => value !== null, () => undefined);
  await time.settle();
  answer = null;
  watches.reset();
  assert.equal(watches.of("a").value, undefined);
  await time.settle();
  assert.equal(watches.of("a").value, null);
  assert.equal(time.timers.size, 0);
});

const pull = { state: "open", head: "abc", merge_state: "clean", checks: [{ state: "passed" }] } as unknown as PullRequest;
const found = (change: Partial<PullRequest>) => ({ latest: { ...pull, ...change } }) as PullRequests;

test("chờ check đang chạy không giới hạn, chờ GitHub nhận commit thì có giới hạn", () => {
  const running = found({ checks: [{ state: "running" }] as PullRequest["checks"] });
  assert.equal(isUnsettled(running, "abc", 50, 0), true);
  assert.equal(isUnsettled(found({ checks: [{ state: "queued" }] as PullRequest["checks"] }), "abc", 50, 0), true);
  assert.equal(isUnsettled(found({}), "abc", 0, 0), false);
  assert.equal(isUnsettled(null, "abc", 0, 0), false);
  for (const waiting of [found({ checks: [] }), found({ merge_state: "unknown" }), found({ head: "cũ" })]) {
    assert.equal(isUnsettled(waiting, "abc", 0, 0), true);
    assert.equal(isUnsettled(waiting, "abc", 3, 0), false);
  }
  assert.equal(isUnsettled(found({ state: "merged", checks: [] }), "abc", 0, 0), false);
});

test("nhánh đã đẩy mà chưa thấy PR thì hỏi thêm ba lần, trừ nhánh chính và nhánh còn commit chưa đẩy", () => {
  const without = (branch: string, latest: PullRequest | null = null) => ({ branch, default_base: "main", latest }) as PullRequests;
  assert.equal(isUnsettled(without("feat/a"), "abc", 0, 0), true);
  assert.equal(isUnsettled(without("feat/a"), "abc", 0, 2), true);
  assert.equal(isUnsettled(without("feat/a"), "abc", 0, 3), false);
  assert.equal(isUnsettled(without("feat/a"), null, 0, 0), false);
  assert.equal(isUnsettled(without("main"), "abc", 0, 0), false);
  const merged = { ...pull, state: "merged" } as PullRequest;
  assert.equal(isUnsettled(without("feat/a", merged), "abc", 0, 0), false);
  assert.equal(isUnsettled(without("feat/a", merged), "def", 0, 0), true);
  assert.equal(isUnsettled(without("feat/a", merged), "def", 0, 3), false);
});

test("mở lại cửa sổ không cho hỏi thêm ba lần nữa, commit mới thì đếm lại", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let calls = 0;
  const read = async () => { calls++; return "chưa có PR"; };
  const isPending = (_value: string, _attempt: number, asked: number) => asked < 3;
  const stop = watches.watch("a", "1", read, isPending, () => undefined);
  await time.pass(30_000);
  assert.equal(calls, 2);
  await time.show(false);
  await time.pass(60_000);
  assert.equal(calls, 2);
  await time.show(true);
  assert.equal(calls, 3);
  await time.pass(30_000);
  assert.equal(calls, 4);
  assert.equal(time.timers.size, 0);
  await time.show(false);
  await time.pass(600_000);
  await time.show(true);
  assert.equal(calls, 5);
  assert.equal(time.timers.size, 0);
  stop();
  watches.watch("a", "2", read, isPending, () => undefined);
  await time.settle();
  assert.equal(calls, 6);
  assert.equal(time.timers.size, 1);
});

test("bấm tải lại thì đọc ngay nhánh đang xem, kể cả lần trước lỗi", async () => {
  const time = fakeClock();
  const watches = createWatches<string>(time.clock);
  let calls = 0;
  const read = async () => { if (calls++ === 0) throw new Error("mất mạng"); return "PR 1"; };
  const stop = watches.watch("a", "1", read, () => false, () => undefined);
  await time.settle();
  watches.again((key) => key === "a");
  watches.again((key) => key !== "a");
  await time.settle();
  assert.equal(calls, 2);
  assert.deepEqual(watches.of("a"), { value: "PR 1" });
  stop();
  watches.again((key) => key === "a");
  assert.equal(calls, 2);
});

test("CI của commit đọc theo lô 100 và lượt chờ chỉ hỏi commit đang chạy, mở lại thì hỏi cả commit hỏng", async () => {
  const asked: string[][] = [];
  const states: Record<string, CommitCheck["state"]> = { c0: "running", c1: "failed", c150: "passed" };
  const read = async (commits: string[]) => {
    asked.push(commits);
    return commits.flatMap((commit) => (states[commit] ? [{ commit, state: states[commit] }] : []));
  };
  const commits = Array.from({ length: 151 }, (_, index) => `c${index}`);
  const first = await readMissingChecks(read, commits, undefined, 0);
  assert.deepEqual(asked.map(({ length }) => length), [100, 51]);
  assert.deepEqual([...first], [["c0", "running"], ["c1", "failed"], ["c150", "passed"]]);
  states.c0 = "passed";
  const second = await readMissingChecks(read, commits, first, 1);
  assert.deepEqual(asked.at(-1), ["c0"]);
  assert.equal(second.get("c0"), "passed");
  assert.equal(second.get("c1"), "failed");
  await readMissingChecks(read, [...commits, "mới"], second, 0);
  assert.equal(asked.slice(3).flat().includes("c1"), true);
  assert.equal(asked.slice(3).flat().includes("c150"), false);
  assert.equal(asked.slice(3).flat().includes("mới"), true);
});
