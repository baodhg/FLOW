import { frameReader, inOrder, KIND, type Frame } from "./frames.ts";
import { say, type Action } from "./notice.ts";

Object.freeze(Object.prototype);

type PageEvent = { type: "alive" | "replaced" | "reload" | "style" } | { type: "problem"; text: string | null };
type Call = { resolve: (value: unknown) => void; reject: (reason: unknown) => void };

const RETRY = 300;
const text = new TextDecoder();
const calls = new Map<number, Call>();
const channels = new Map<number, (index: number, message: unknown) => void>();
let lastId = 0;
let isReplaced = false;

class Channel<Message> {
  readonly id = nextId();
  onmessage: (message: Message) => void = () => undefined;

  constructor() {
    channels.set(this.id, inOrder<unknown>((message) => this.onmessage(message as Message)));
  }

  toJSON(): string {
    return `__CHANNEL__:${this.id}`;
  }
}

const session = enter();
const connected = session.then(connect);
connected.catch(() => undefined);

async function invoke(command: string, input: object = {}): Promise<unknown> {
  await connected;
  const call = nextId();
  const answer = new Promise<unknown>((resolve, reject) => calls.set(call, { resolve, reject }));
  const sent = await post("/api/invoke", JSON.stringify(input), { "X-Flow-Command": command, "X-Flow-Call": String(call) });
  if (!sent.ok) {
    calls.delete(call);
    throw new Error(`The page was refused: ${sent.status}`);
  }
  return answer;
}

window.__TAURI__ = { core: { invoke, Channel } };
window.addEventListener("hashchange", () => location.reload());

function nextId(): number {
  lastId += 1;
  return lastId;
}

async function enter(): Promise<string> {
  const code = location.hash.slice(1);
  if (code) {
    history.replaceState(null, "", location.pathname);
    const entered = await fetch("/api/enter", { method: "POST", body: code });
    if (entered.ok) window.name = await entered.text();
  }
  return window.name;
}

async function post(path: string, body: string, headers: Record<string, string> = {}): Promise<Response> {
  return fetch(path, { method: "POST", body, headers: { ...headers, "X-Flow-Session": await session } });
}

async function connect(): Promise<void> {
  const stream = await post("/api/stream", "");
  if (!stream.ok || !stream.body) {
    say("This page is not signed in. Press Enter in the terminal running npm run web to open a new one.");
    throw new Error("the page has no session");
  }
  void follow(stream.body.getReader());
}

async function follow(stream: ReadableStreamDefaultReader<Uint8Array>): Promise<void> {
  const read = frameReader();
  try {
    for (let part = await stream.read(); !part.done; part = await stream.read()) read(part.value).forEach(receive);
  } catch (error) {
    console.warn("FLOW stopped answering", error);
  }
  if (isReplaced) return;
  say("The connection to FLOW ended. The page reloads when FLOW answers.");
  while (!(await isServed())) await new Promise((resolve) => setTimeout(resolve, RETRY));
  location.reload();
}

const isServed = () => fetch("/").then((page) => page.ok, () => false);

function receive({ kind, id, index, payload }: Frame): void {
  const message = kind === KIND.channelBytes || kind === KIND.answerBytes ? payload.buffer : JSON.parse(text.decode(payload));
  if (kind === KIND.page) return obey(message);
  if (kind === KIND.channelJson || kind === KIND.channelBytes) return channels.get(id)?.(index, message);
  const call = calls.get(id);
  calls.delete(id);
  if (kind === KIND.failure) call?.reject(message);
  else call?.resolve(message);
}

function obey(event: PageEvent): void {
  if (event.type === "reload") location.reload();
  if (event.type === "style") refreshStyle();
  if (event.type === "problem") say(event.text);
  if (event.type === "replaced") {
    isReplaced = true;
    const reopen: Action = { label: "Use FLOW here", run: () => location.reload() };
    say("FLOW is open in another window.", reopen);
  }
}

function refreshStyle(): void {
  const old = document.querySelector<HTMLLinkElement>('link[rel="stylesheet"]');
  if (!old) return;
  const fresh = old.cloneNode() as HTMLLinkElement;
  fresh.href = `app.css?at=${Date.now()}`;
  fresh.onload = () => old.remove();
  old.after(fresh);
}
