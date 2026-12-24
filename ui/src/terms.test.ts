import assert from "node:assert/strict";
import { test } from "node:test";
import { bestLine, markedRanges, queryTerms } from "./terms.ts";

const marked = (text: string, query: string) => markedRanges(text, queryTerms(query)).map(([start, end]) => text.slice(start, end));

test("tách tên định danh giống lõi", () => {
  assert.deepEqual([...queryTerms("refreshToken HTTPServer")], ["refresh", "token", "http", "server"]);
});

test("đánh dấu trọn cụm khi các phần đứng liền nhau", () => {
  assert.deepEqual(marked("fn refresh_token(user) { refreshToken() }", "refreshToken"), ["refresh_token", "refreshToken"]);
});

test("không đánh dấu phần nằm giữa một từ khác", () => {
  assert.deepEqual(marked("tokenize(token)", "token"), ["token"]);
});

test("câu tìm không dấu khớp chữ có dấu, đúng vị trí", () => {
  assert.deepEqual(marked("Đổi mật khẩu của bạn", "doi mat khau"), ["Đổi", "mật", "khẩu"]);
  assert.deepEqual(marked("xem đo\u0309\u0302i nhé", "đổi"), ["đo\u0309\u0302i"]);
});

test("dòng đại diện là dòng khớp nhiều từ nhất, không khớp thì dòng đầu có chữ", () => {
  const terms = queryTerms("secret path");
  assert.equal(bestLine(["", "secret", "secret path"], terms), 2);
  assert.equal(bestLine(["", "none"], terms), 1);
});
