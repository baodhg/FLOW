import assert from "node:assert/strict";
import { test } from "node:test";
import { CounterLedger, Total, kindOf, plain, quantile } from "./ledger.ts";

const counted = (...numbers: number[]) => numbers.map((number) => `n=${number};\r\n`).join("");

test("đủ mọi dòng và mỗi lần gõ tới đúng một lần thì không có lỗi", () => {
  const ledger = new CounterLedger();
  assert.deepEqual(ledger.check(counted(1, 2)), []);
  ledger.send("mark-1");
  assert.deepEqual(ledger.check(`${counted(1, 2)}got <mark-1>\r\n${counted(3)}`), []);
  assert.equal(ledger.last, 3);
});

test("mất dòng, thiếu phần đã thấy và gõ tới hai lần đều thành lỗi", () => {
  const ledger = new CounterLedger();
  assert.deepEqual(ledger.check(counted(1, 3)), ["line 2 holds 3"]);
  assert.deepEqual(ledger.check(counted(1)), ["1 lines are left of 2"]);
  ledger.send("mark-1");
  assert.deepEqual(ledger.check(counted(1, 2)), ["the input mark-1 arrived 0 times"]);
  assert.deepEqual(ledger.check(`${counted(1, 2)}got <mark-1>got <mark-1>`), ["the input mark-1 arrived 2 times"]);
});

test("agent trả lời đúng tổng mới được tính, câu hỏi không tự trả lời chính nó", () => {
  const total = new Total();
  const first = total.ask(7);
  assert.equal(total.isAnswered(first), false);
  assert.equal(total.isAnswered("TOTAL=70"), false);
  assert.equal(total.isAnswered("\u001b[1mTOTAL\u001b[0m = 7\r\n"), true);
  const second = total.ask(5);
  assert.equal(total.isAnswered(`TOTAL=7 ${second}`), false);
  assert.equal(total.isAnswered("TOTAL=12"), true);
});

test("lượt chạy lại bắt đầu từ tổng khác nên câu trả lời cũ trên màn hình không được tính", () => {
  const total = new Total(4200);
  assert.match(total.ask(1), /starts at 4200\./);
  assert.equal(total.isAnswered("TOTAL=1\nTOTAL=4200"), false);
  assert.equal(total.isAnswered("TOTAL=1\nTOTAL=4201"), true);
});

test("bỏ mã điều khiển terminal, giữ chữ", () => {
  assert.equal(plain("\u001b]0;title\u0007\u001b[38;5;2mgreen\u001b[0m\u001b(B"), "green");
});

test("năm kiểu vòng lần lượt thay nhau", () => {
  assert.deepEqual([0, 1, 2, 3, 4, 5].map(kindOf), ["web", "app", "web-killed", "app-killed", "takeover", "web"]);
});

test("phân vị của dãy rỗng là không có, không phải 0", () => {
  assert.equal(quantile([], 0.5), undefined);
  assert.equal(quantile([3, 1, 2], 0.5), 2);
  assert.equal(quantile([3, 1, 2], 1), 3);
});
