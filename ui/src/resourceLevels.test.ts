import assert from "node:assert/strict";
import { test } from "node:test";
import { driveHealthLevel, driveHeatLevel, loadLevel, pressureLevel, processorHeatLevel, processorLevel, swapLevel, volumeLevel } from "./resourceLevels.ts";

test("mỗi số đo đổi mức đúng ở ngưỡng cao và ngưỡng nguy hiểm", () => {
  assert.deepEqual([59, 60, 84, 85].map(processorLevel), ["good", "high", "high", "danger"]);
  assert.deepEqual([79, 80, 95].map(processorHeatLevel), ["good", "high", "danger"]);
  assert.deepEqual([59, 60, 70].map(driveHeatLevel), ["good", "high", "danger"]);
  assert.deepEqual([79, 80, 90].map((used) => volumeLevel(used, 100)), ["good", "high", "danger"]);
  assert.deepEqual([7, 8, 16].map((used) => swapLevel(used, 32)), ["good", "high", "danger"]);
});

test("tải hệ thống tính theo số nhân của máy, không theo con số trần", () => {
  assert.equal(loadLevel(11.9, 12), "good");
  assert.equal(loadLevel(11.9, 8), "high");
  assert.equal(loadLevel(24, 12), "danger");
  assert.equal(loadLevel(5, 0), undefined);
});

test("RAM theo áp lực macOS báo, ổ đĩa hỏng thì luôn là nguy hiểm", () => {
  assert.deepEqual([pressureLevel("normal"), pressureLevel("warning"), pressureLevel("critical"), pressureLevel(null)], ["good", "high", "danger", undefined]);
  assert.deepEqual([driveHealthLevel(100, true), driveHealthLevel(20, true), driveHealthLevel(10, null), driveHealthLevel(100, false)], ["good", "high", "danger", "danger"]);
});

test("không đọc được thì không có mức nào, không coi là bình thường", () => {
  assert.equal(processorLevel(null), undefined);
  assert.equal(processorHeatLevel(undefined), undefined);
  assert.equal(driveHealthLevel(null, null), undefined);
});
