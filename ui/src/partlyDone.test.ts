import assert from "node:assert/strict";
import { test } from "node:test";
import { landing } from "./partlyDone.ts";

const failing = (code: string) => async () => Promise.reject({ error: { code, message: "x", hint: null, causes: [] }, meta: { request_id: "" } });

test("việc đã xong một phần vẫn được ghi là đã xong và lỗi vẫn báo ra", async () => {
  let landed = 0;
  const land = () => void (landed += 1);
  await assert.rejects(landing(failing("partly_done"), land));
  assert.equal(landed, 1);
  await assert.rejects(landing(failing("workspace_unreadable"), land));
  await assert.rejects(landing(async () => { throw new Error("x"); }, land));
  assert.equal(landed, 1);
  assert.equal(await landing(async () => "mã commit", land), "mã commit");
  assert.equal(landed, 2);
});
