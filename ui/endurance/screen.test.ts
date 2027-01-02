import assert from "node:assert/strict";
import { test } from "node:test";
import { setTimeout as pause } from "node:timers/promises";
import { Total } from "./ledger.ts";
import { Screen } from "./screen.ts";

test("câu trả lời vẽ thành nhiều mảnh vẫn đọc được trên màn hình", async () => {
  const total = new Total(100);
  total.ask(7);
  const drawn = "\u001b[2;1HTOTAL\u001b[9;1HGenerating...\u001b[2;6H=107\u001b[9;14H";
  assert.equal(total.isAnswered(drawn), false);
  const screen = new Screen();
  screen.write(new TextEncoder().encode(drawn));
  await pause(50);
  assert.equal(total.isAnswered(screen.text()), true);
});
