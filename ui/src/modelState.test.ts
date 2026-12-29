import assert from "node:assert/strict";
import { test } from "node:test";
import { modelStatus, nextCheck } from "./modelState.ts";
import type { ModelState } from "./modelState.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

test("mỗi trạng thái model có chữ và dấu riêng", () => {
  const states: ModelState[] = [{ state: "ready" }, { state: "loading" }, { state: "unreachable", reason: "connection refused" }, { state: "failed", reason: "status 500" }];
  assert.deepEqual(
    states.map((data) => modelStatus({ data })),
    [
      { text: "Sẵn sàng", mark: "ready" },
      { text: "Đang nạp", mark: "loading" },
      { text: "Không kết nối được", mark: "unreachable", reason: "connection refused" },
      { text: "Lỗi", mark: "failed", reason: "status 500" },
    ],
  );
});

test("chưa hỏi xong thì không báo sẵn sàng", () => {
  assert.deepEqual(modelStatus({}), { text: "Đang kiểm tra", mark: "checking" });
});

test("không hỏi được trạng thái thì hiện lỗi và nguyên nhân", () => {
  const failure = { error: { code: "invalid_argument", message: "not a loopback address", hint: null, causes: [] }, meta: { request_id: "1" } };
  assert.deepEqual(modelStatus({ failure }), { text: "Lỗi", mark: "failed", reason: "not a loopback address" });
});

test("đang nạp thì hỏi lại nhanh hơn lúc sẵn sàng", () => {
  assert.ok(nextCheck({ state: "loading" }) < nextCheck({ state: "ready" }));
});
