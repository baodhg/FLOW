import assert from "node:assert/strict";
import { test } from "node:test";
import { modelStatus, nextCheck } from "./modelState.ts";
import type { ModelState } from "./modelState.ts";

test("mỗi trạng thái model có chữ và dấu riêng", () => {
  const states: ModelState[] = [{ state: "ready" }, { state: "loading" }, { state: "unreachable", reason: "connection refused" }, { state: "failed", reason: "status 500" }];
  assert.deepEqual(
    states.map((data) => modelStatus({ data })),
    [
      { text: "Sẵn sàng", icon: "done" },
      { text: "Đang nạp", icon: "current" },
      { text: "Không kết nối được", icon: "failed", reason: "connection refused" },
      { text: "Lỗi", icon: "failed", reason: "status 500" },
    ],
  );
});

test("chưa hỏi xong thì không báo sẵn sàng", () => {
  assert.deepEqual(modelStatus({}), { text: "Đang kiểm tra", icon: "idle" });
});

test("không hỏi được trạng thái thì hiện lỗi và nguyên nhân", () => {
  const failure = { error: { code: "invalid_argument", message: "not a loopback address", hint: null, causes: [] }, meta: { request_id: "1" } };
  assert.deepEqual(modelStatus({ failure }), { text: "Lỗi", icon: "failed", reason: "not a loopback address" });
});

test("đang nạp thì hỏi lại nhanh hơn lúc sẵn sàng", () => {
  assert.ok(nextCheck({ state: "loading" }) < nextCheck({ state: "ready" }));
});
