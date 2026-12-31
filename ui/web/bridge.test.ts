import assert from "node:assert/strict";
import { test } from "node:test";
import { KIND } from "./frames.ts";

type Asked = { path: string; page: string | null; session: string | null };
type Answers = Record<string, (() => Response | Promise<Response>)[]>;

const PAGE = "00000000000000aa-1";
const refused = (status: number) => () => new Response("", { status });
const lost = () => Promise.reject(new TypeError("no server"));
let opened = 0;

function frame(kind: number, id: number, value: unknown): Uint8Array<ArrayBuffer> {
  const payload = new TextEncoder().encode(JSON.stringify(value));
  const bytes = new Uint8Array(13 + payload.length);
  const head = new DataView(bytes.buffer);
  head.setUint32(0, payload.length);
  head.setUint8(4, kind);
  head.setUint32(5, id);
  bytes.set(payload, 13);
  return bytes;
}

const frames = (...events: object[]) => new Uint8Array(events.flatMap((event) => [...frame(KIND.page, 0, event)]));

const seated = (body: BodyInit) => new Response(body, { headers: { "X-Flow-Page": PAGE, "X-Flow-Channels": "65536" } });
const stream = (...events: object[]) => () => seated(frames(...events));
const settled = () => new Promise((resolve) => setTimeout(resolve, 10));

function held<Value>() {
  let give: (value: Value) => void = () => undefined;
  let fail: (reason: Error) => void = () => undefined;
  const value = new Promise<Value>((resolve, reject) => { give = resolve; fail = reject; });
  return { value, give, fail };
}

function openStream() {
  let feed: ReadableStreamDefaultController<Uint8Array> | undefined;
  const body = new ReadableStream<Uint8Array>({ start: (controller) => { feed = controller; } });
  return {
    answer: () => seated(body),
    send: async (...parts: Uint8Array[]) => { parts.forEach((part) => feed?.enqueue(part)); await settled(); },
    end: async () => { feed?.close(); await settled(); },
    break: async () => { feed?.error(new TypeError("cut off")); await settled(); },
  };
}

function outcome(call: Promise<unknown>) {
  const seen: string[] = [];
  call.then((value) => seen.push(`answered ${JSON.stringify(value)}`), (reason) => seen.push(reason instanceof Error ? reason.message : `failed ${JSON.stringify(reason)}`));
  return seen;
}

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
  const invoke = (command: string) => outcome(window.__TAURI__!.core.invoke(command));
  const submissions = () => asked.filter(({ path }) => path === "/api/invoke").length;
  return { asked, said, window, invoke, submissions, reloads: () => reloads, press: () => press?.() };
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

const UNKNOWN = "FLOW lost the connection before the answer came. The command may have run; check the current state before you repeat it.";
const NOT_SENT = "This page is not connected to FLOW, so the command was not sent.";
const MOVED = "FLOW no longer takes commands from this page.";
const accepted = () => new Response("");

test("trang khác thay chỗ thì lệnh đang chờ báo mất câu trả lời, còn kết quả nhận trước đó vẫn thành công", async () => {
  const line = openStream();
  const page = await visit("secret", { "/api/stream": [line.answer], "/api/invoke": [accepted, accepted] });
  const early = page.invoke("read_settings");
  const late = page.invoke("start_agent");
  await settled();
  await line.send(frame(KIND.answerJson, 1, "early"), frame(KIND.page, 0, { type: "replaced" }));
  assert.deepEqual(early, ['answered "early"']);
  assert.deepEqual(late, [UNKNOWN]);
  await line.send(frame(KIND.answerJson, 2, "of the other page"), frame(KIND.failure, 1, "again"));
  assert.deepEqual([early.length, late], [1, [UNKNOWN]]);
  assert.equal(page.submissions(), 2);
});

for (const [how, lose] of [["đóng", "end"], ["đứt", "break"]] as const) {
  test(`luồng ${how} thì mọi lệnh đang chờ kết thúc một lần và không lệnh nào được gửi lại`, async () => {
    const line = openStream();
    const back = held<Response>();
    const page = await visit("secret", { "/api/stream": [line.answer], "/api/invoke": [accepted, accepted], "/api/return": [() => back.value] });
    const calls = [page.invoke("start_agent"), page.invoke("stop_agent")];
    await settled();
    await line[lose]();
    assert.deepEqual(calls, [[UNKNOWN], [UNKNOWN]]);
    const after = page.invoke("start_agent");
    await settled();
    assert.deepEqual(after, [NOT_SENT]);
    back.give(new Response(""));
    await settled();
    assert.equal(page.reloads(), 1);
    assert.equal(page.submissions(), 2);
  });
}

test("bị thay chỗ khi yêu cầu chưa có phản hồi thì lệnh báo ngay, phản hồi tới muộn không đổi được kết quả", async () => {
  for (const finish of ["accept", "refuse", "fail"] as const) {
    const line = openStream();
    const sending = held<Response>();
    const page = await visit("secret", { "/api/stream": [line.answer], "/api/invoke": [() => sending.value] });
    const call = page.invoke("start_agent");
    await settled();
    await line.send(frame(KIND.page, 0, { type: "replaced" }));
    assert.deepEqual(call, [UNKNOWN]);
    if (finish === "accept") sending.give(new Response(""));
    if (finish === "refuse") sending.give(new Response("", { status: 409 }));
    if (finish === "fail") sending.fail(new TypeError("no server"));
    await settled();
    assert.deepEqual(call, [UNKNOWN]);
    assert.equal(page.submissions(), 1);
  }
});

test("yêu cầu hỏng giữa đường thì không nói là lệnh chưa chạy, và câu trả lời tới sau bị bỏ qua", async () => {
  const line = openStream();
  const page = await visit("secret", { "/api/stream": [line.answer], "/api/invoke": [lost, accepted] });
  const call = page.invoke("start_agent");
  await settled();
  assert.deepEqual(call, [UNKNOWN]);
  await line.send(frame(KIND.answerJson, 1, "late"));
  assert.deepEqual(call, [UNKNOWN]);
  const next = page.invoke("read_settings");
  await line.send(frame(KIND.answerJson, 2, "fine"), frame(KIND.answerJson, 2, "twice"));
  assert.deepEqual(next, ['answered "fine"']);
  assert.equal(page.submissions(), 2);
});

test("câu trả lời tới trước phản hồi của yêu cầu thì lệnh thành công, dù yêu cầu hỏng sau đó", async () => {
  const line = openStream();
  const sending = held<Response>();
  const page = await visit("secret", { "/api/stream": [line.answer], "/api/invoke": [() => sending.value] });
  const call = page.invoke("read_settings");
  await settled();
  await line.send(frame(KIND.answerJson, 1, "fine"));
  assert.deepEqual(call, ['answered "fine"']);
  sending.fail(new TypeError("no server"));
  await settled();
  assert.deepEqual(call, ['answered "fine"']);
});

test("lõi từ chối thì lệnh nêu lý do từ chối, lệnh khác vẫn nhận được kết quả", async () => {
  const line = openStream();
  const page = await visit("secret", { "/api/stream": [line.answer], "/api/invoke": [refused(409), refused(400), accepted, accepted] });
  const calls = ["one", "two", "three", "four"].map(page.invoke);
  await settled();
  await line.send(frame(KIND.answerJson, 1, "late"), frame(KIND.answerJson, 3, "fine"), frame(KIND.failure, 4, "denied"));
  assert.deepEqual(calls, [[MOVED], ["The page was refused: 400"], ['answered "fine"'], ['failed "denied"']]);
});
