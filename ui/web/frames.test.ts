import assert from "node:assert/strict";
import { test } from "node:test";
import { frameReader, inOrder, KIND } from "./frames.ts";

function frame(kind: number, id: number, index: number, text: string): Uint8Array {
  const payload = new TextEncoder().encode(text);
  const bytes = new Uint8Array(13 + payload.length);
  const view = new DataView(bytes.buffer);
  view.setUint32(0, payload.length);
  view.setUint8(4, kind);
  view.setUint32(5, id);
  view.setUint32(9, index);
  bytes.set(payload, 13);
  return bytes;
}

test("ghép lại khung bị cắt ở bất kỳ byte nào", () => {
  const sent = new Uint8Array([...frame(KIND.channelJson, 4294967295, 7, '"xin chào"'), ...frame(KIND.answerBytes, 2, 0, "")]);
  for (let cut = 0; cut <= sent.length; cut += 1) {
    const read = frameReader();
    const frames = [...read(sent.slice(0, cut)), ...read(sent.slice(cut))];
    assert.deepEqual(frames.map(({ kind, id, index, payload }) => [kind, id, index, new TextDecoder().decode(payload)]), [
      [KIND.channelJson, 4294967295, 7, '"xin chào"'],
      [KIND.answerBytes, 2, 0, ""],
    ]);
  }
});

test("tin tới sớm chờ tin trước nó", () => {
  const seen: string[] = [];
  const take = inOrder<string>((message) => seen.push(message));
  take(1, "b");
  take(2, "c");
  assert.deepEqual(seen, []);
  take(0, "a");
  assert.deepEqual(seen, ["a", "b", "c"]);
});
