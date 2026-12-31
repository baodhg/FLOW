import assert from "node:assert/strict";
import { test } from "node:test";

type Asked = { path: string; page: string | null; session: string | null };
type Answers = Record<string, (() => Response | Promise<Response>)[]>;

const PAGE = "00000000000000aa-1";
const refused = (status: number) => () => new Response("", { status });
const lost = () => Promise.reject(new TypeError("no server"));
let opened = 0;

function frames(...events: object[]): Uint8Array<ArrayBuffer> {
  const sent = events.map((event) => {
    const payload = new TextEncoder().encode(JSON.stringify(event));
    const frame = new Uint8Array(13 + payload.length);
    new DataView(frame.buffer).setUint32(0, payload.length);
    frame[4] = 5;
    frame.set(payload, 13);
    return [...frame];
  });
  return new Uint8Array(sent.flat());
}

const stream = (...events: object[]) => () => new Response(frames(...events), { headers: { "X-Flow-Page": PAGE, "X-Flow-Channels": "65536" } });

async function visit(name: string, answers: Answers) {
  const asked: Asked[] = [];
  const said: string[] = [];
  let press: (() => void) | undefined;
  let reloads = 0;
  const element = () => {
    const self = {
      style: {},
      setAttribute: () => undefined,
      remove: () => undefined,
      append: (part: unknown) => typeof part === "string" && said.push(part),
      set onclick(run: () => void) { press = run; },
    };
    return self;
  };
  const window = { name, addEventListener: () => undefined } as unknown as Window & typeof globalThis;
  Object.assign(globalThis, {
    window,
    location: { hash: "", pathname: "/", reload: () => { reloads += 1; } },
    document: { createElement: element, body: { append: () => undefined } },
    fetch: async (path: string, { headers = {} }: { headers?: Record<string, string> } = {}) => {
      asked.push({ path, page: headers["X-Flow-Page"] ?? null, session: headers["X-Flow-Session"] ?? null });
      const next = answers[path]?.shift();
      return next ? next() : new Promise<Response>(() => undefined);
    },
  });
  opened += 1;
  await import(`./bridge.ts?visit=${opened}`);
  await new Promise((resolve) => setTimeout(resolve, 30));
  return { asked, said, window, reloads: () => reloads, press: () => press?.() };
}

test("người dùng mở trang thì xin chỗ mới, còn mất luồng thì tự quay lại bằng tên trang cũ", async () => {
  const first = await visit("secret", { "/api/stream": [stream()], "/api/return": [refused(200)] });
  assert.deepEqual(first.asked, [
    { path: "/api/stream", page: "new", session: "secret" },
    { path: "/api/return", page: PAGE, session: "secret" },
  ]);
  assert.equal(first.reloads(), 1);
  const second = await visit(first.window.name, { "/api/stream": [stream({ type: "alive" }, { type: "replaced" })] });
  assert.deepEqual(second.asked, [{ path: "/api/stream", page: PAGE, session: "secret" }]);
  assert.equal(second.window.name, "secret");
  assert.equal(second.reloads(), 0);
});

test("tự quay lại mà bị từ chối thì dừng, chỉ giành chỗ khi người dùng bấm nút", async () => {
  const stale = await visit(`secret ${PAGE}`, { "/api/stream": [refused(409)] });
  assert.deepEqual(stale.asked.map(({ path }) => path), ["/api/stream"]);
  assert.equal(stale.reloads(), 0);
  assert.deepEqual(stale.said, ["FLOW is open in another window."]);
  stale.press();
  assert.equal(stale.reloads(), 1);
  const taken = await visit(stale.window.name, { "/api/stream": [stream({ type: "replaced" })] });
  assert.equal(taken.asked[0]?.page, "new");
});

test("trang khác đã giữ chỗ khi hỏi lại thì trang ở yên, không tải lại", async () => {
  const page = await visit("secret", { "/api/stream": [stream()], "/api/return": [refused(409)] });
  assert.equal(page.reloads(), 0);
  assert.equal(page.window.name, "secret");
  assert.equal(page.said.at(-1), "FLOW is open in another window.");
});

test("giao diện dựng lại thì trang tải lại bằng tên của mình, không giành chỗ", async () => {
  const page = await visit("secret", { "/api/stream": [stream({ type: "reload" })] });
  assert.equal(page.window.name, `secret ${PAGE}`);
  assert.ok(page.reloads() > 0);
});

test("trang mới chưa kịp nối thì lần tự thử lại không còn quyền giành chỗ", async () => {
  const page = await visit("secret", { "/api/stream": [lost], "/api/return": [refused(200)] });
  assert.deepEqual(page.asked.map(({ page: name }) => name), ["new", "unseated"]);
  assert.equal(page.window.name, "secret unseated");
  assert.equal(page.reloads(), 1);
});

test("lõi chưa chạy lúc trang vừa tải lại thì hỏi lại tới khi có trả lời và giữ nguyên tên", async () => {
  const page = await visit(`secret ${PAGE}`, { "/api/stream": [lost], "/api/return": [lost, refused(200)] });
  await new Promise((resolve) => setTimeout(resolve, 350));
  assert.deepEqual(page.asked.map(({ path, page: name }) => [path, name]), [["/api/stream", PAGE], ["/api/return", PAGE], ["/api/return", PAGE]]);
  assert.equal(page.window.name, `secret ${PAGE}`);
  assert.equal(page.reloads(), 1);
});
