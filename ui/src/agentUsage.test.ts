import assert from "node:assert/strict";
import { test } from "node:test";
import { bucketsOf, cacheShare, changeFromBefore, compact, dotCounts, groupBy, niceStep, partsOf, placeOf, quotaKey, quotaScopeLabel, quotaRemaining, quotaState, rowsIn, workOf } from "./agentUsage.ts";
import type { UsageRow } from "./agentUsage.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const NOW = new Date(2026, 11, 25, 11, 20).getTime();
const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 5).getTime();
const row = (change: Partial<UsageRow> = {}): UsageRow => ({
  at: at(25, 9),
  agent: "claude",
  model: "opus",
  repo: "flow",
  folder: null,
  branch: "main",
  session: "a",
  fresh: 10,
  cache_read: 70,
  cache_write: 20,
  output: 20,
  thinking: 5,
  ...change,
});

test("token mới không tính đọc cache, suy nghĩ nằm sẵn trong đầu ra", () => {
  assert.equal(workOf(row()), 50);
  assert.equal(workOf(row({ cache_write: null })), 30);
});

test("hôm nay có 24 giờ, giờ chưa tới được đánh dấu và mang số hôm qua", () => {
  const rows = [row(), row({ at: at(24, 15), output: 100 })];
  const parts = partsOf(rows, "agent", "work");
  const buckets = bucketsOf(rows, "today", parts, "agent", "work", NOW);
  assert.equal(buckets.length, 24);
  assert.equal(buckets[9]!.total, 50);
  assert.equal(buckets[11]!.isAhead, false);
  assert.equal(buckets[12]!.isAhead, true);
  assert.equal(buckets[15]!.before, 130);
});

test("tổng các cột bằng tổng các dòng ở mọi cách chia", () => {
  const rows = ["m1", "m2", "m3", "m4", "m5"].map((model, index) => row({ model, output: index * 10, at: at(20 + index, 3) }));
  const total = rowsIn(rows, "week", NOW).reduce((sum, item) => sum + workOf(item), 0);
  for (const split of ["agent", "token", "model"] as const) {
    const parts = partsOf(rows, split, "work");
    assert.ok(parts.length <= 4);
    assert.equal(bucketsOf(rows, "week", parts, split, "work", NOW).reduce((sum, bucket) => sum + bucket.total, 0), total);
  }
});

test("model thừa gộp vào Khác kèm số model", () => {
  const rows = ["m1", "m2", "m3", "m4", "m5"].map((model, index) => row({ model, output: 100 - index }));
  assert.equal(partsOf(rows, "model", "work").at(-1)!.label, "Khác (2)");
});

test("so với cùng khoảng trước, không có gì để so thì bỏ trống", () => {
  assert.equal(changeFromBefore([row()], "today", "work", NOW), null);
  assert.equal(changeFromBefore([row(), row({ at: at(24, 9), output: 70 })], "today", "work", NOW), -0.5);
  assert.equal(changeFromBefore([row(), row({ at: at(24, 13) })], "today", "work", NOW), null);
});

test("nhóm theo nơi tách phiên ngoài vùng theo tên thư mục", () => {
  const outside = { repo: null, branch: null };
  const groups = groupBy([row(), row({ ...outside, folder: "flow", output: 0 }), row({ ...outside, fresh: 0, output: 0 })], placeOf, "work");
  assert.deepEqual(groups.map(({ id }) => id), ["flow\nmain", "flow", ""]);
});

test("tỉ lệ đọc cache tính trên đầu vào", () => {
  assert.equal(cacheShare([row()]), 0.7);
  assert.equal(cacheShare([]), null);
});

test("hạn mức qua giờ đặt lại thì không còn dùng được", () => {
  const quota = { agent: "codex", window_minutes: 300, used_percent: 62, resets_at: NOW + 60_000, seen_at: NOW };
  assert.equal(quotaState(quota, NOW), "fresh");
  assert.equal(quotaState({ ...quota, seen_at: NOW - 11 * 60_000 }, NOW), "old");
  assert.equal(quotaState({ ...quota, resets_at: NOW }, NOW), "reset");
});

test("số viết gọn theo K, M, B", () => {
  assert.equal(compact(940), "940");
  assert.equal(compact(18_420), "18,4K");
  assert.equal(compact(999_960), "1M");
  assert.equal(compact(2_340_000), "2,3M");
  assert.equal(compact(412_000_000), "412M");
});

test("số chấm làm tròn theo tổng, cột có số luôn có ít nhất một chấm", () => {
  assert.deepEqual(dotCounts([1.4, 1.4], 1), [1, 2]);
  assert.deepEqual(dotCounts([0.1, 0], 1), [1, 0]);
  assert.deepEqual(dotCounts([0, 0], 1), [0, 0]);
  assert.equal(niceStep(1_300, 13), 100);
  assert.equal(niceStep(1_301, 13), 200);
});

test("hạn mức chỉ tính phần còn lại khi ảnh đúng thời điểm và tách đúng gói", () => {
  const q = { agent: "codex", scope: "codex", plan: "pro", window_minutes: 300, used_percent: 80, resets_at: NOW + 60000, seen_at: NOW };
  assert.equal(quotaRemaining(q, NOW), 20);
  assert.equal(quotaRemaining({ ...q, used_percent: 100 }, NOW), 0);
  assert.equal(quotaRemaining(q, NOW - 1), null);
  assert.equal(quotaRemaining(q, q.resets_at), null);
  assert.equal(quotaRemaining({ ...q, seen_at: NOW - 660000 }, NOW), null);
  assert.notEqual(quotaKey(q), quotaKey({ ...q, plan: "team" }));
  assert.notEqual(quotaKey(q), quotaKey({ ...q, scope: "codex_spark" }));
});

test("phân biệt hai mã Spark cùng gói và cửa sổ, giữ nhãn ngắn khi chỉ có một mã", () => {
  const a = { agent: "codex", scope: "codex_spark", plan: "pro", window_minutes: 300, used_percent: 5, resets_at: NOW + 60000, seen_at: NOW };
  const b = { ...a, scope: "codex-spark", used_percent: 21 };
  const keys = new Set([quotaKey(a), quotaKey(b)]);
  assert.equal(quotaScopeLabel(a, keys), "codex_spark");
  assert.equal(quotaScopeLabel(b, keys), "codex-spark");
  assert.equal(quotaScopeLabel(b, new Set([quotaKey(b)])), "Spark");
  for (const other of [{ ...b, plan: "team" }, { ...b, window_minutes: 60 }, { ...b, agent: "other" }]) {
    assert.equal(quotaScopeLabel(a, new Set([quotaKey(a), quotaKey(other)])), "Spark");
  }
  assert.equal(quotaScopeLabel({ ...a, scope: "codex" }, keys), "Codex");
  assert.equal(quotaScopeLabel({ ...a, scope: "default" }, keys), undefined);
});
