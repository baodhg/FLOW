import { frameReader, inOrder, KIND, type Frame } from "./frames.ts";
import { say } from "./notice.ts";

Object.freeze(Object.prototype);

type PageEvent = { type: "alive" | "replaced" | "reload" | "style" } | { type: "problem"; text: string | null };
type Place = { page: string; firstChannel: number };
type Call = { resolve: (value: unknown) => void; reject: (reason: unknown) => void };

const RETRY = 300;
const MOST_CHANNELS = 65536;
const REPLACED = 409;
const NEW_PAGE = "new";
const UNSEATED = "unseated";
const text = new TextDecoder();
const calls = new Map<number, Call>();
const channels = new Map<number, (index: number, message: unknown) => void>();
let lastCall = 0;
let lastChannel = 0;
let place: Place | undefined;
let isReplaced = false;
let isLost = false;

class Channel<Message> {
  readonly id = nextChannel();
  onmessage: (message: Message) => void = () => undefined;

  constructor() {
    channels.set(this.id, inOrder<unknown>((message) => this.onmessage(message as Message)));
  }

  toJSON(): string {
    if (!place) throw new Error("This page is not connected to FLOW.");
    return `__CHANNEL__:${place.firstChannel + this.id}`;
  }
}

const [kept = "", claim = NEW_PAGE] = window.name.split(" ");
window.name = kept;
const session = enter();
const connected = session.then(connect);
connected.catch(() => undefined);

async function invoke(command: string, input: object = {}): Promise<unknown> {
  const { page } = await connected;
  if (isLost) throw new Error("This page is not connected to FLOW, so the command was not sent.");
  const body = JSON.stringify(input);
  lastCall += 1;
  const call = lastCall;
  const answer = new Promise<unknown>((resolve, reject) => calls.set(call, { resolve, reject }));
  void post("/api/invoke", body, { "X-Flow-Page": page, "X-Flow-Command": command, "X-Flow-Call": String(call) }).then(
    ({ ok, status }) => ok || take(call)?.reject(refusal(status)),
    () => take(call)?.reject(unanswered()),
  );
  return answer;
}

const refusal = (status: number) => new Error(status === REPLACED ? "FLOW no longer takes commands from this page." : `The page was refused: ${status}`);
const unanswered = () => new Error("FLOW lost the connection before the answer came. The command may have run; check the current state before you repeat it.");

function take(call: number): Call | undefined {
  const waiting = calls.get(call);
  calls.delete(call);
  return waiting;
}

function loseConnection(): void {
  isLost = true;
  for (const call of [...calls.keys()]) take(call)?.reject(unanswered());
}

window.__TAURI__ = { core: { invoke, Channel } };
window.addEventListener("hashchange", () => location.reload());

function nextChannel(): number {
  lastChannel += 1;
  if (lastChannel >= MOST_CHANNELS) throw new Error("This page opened too many channels. Reload it.");
  return lastChannel;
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

async function connect(): Promise<Place> {
  const stream = await post("/api/stream", "", { "X-Flow-Page": claim }).catch((error) => {
    void comeBack(claim === NEW_PAGE ? UNSEATED : claim);
    throw error;
  });
  if (stream.status === REPLACED) {
    leave();
    throw new Error("FLOW is open in another window.");
  }
  if (!stream.ok || !stream.body) {
    say("This page is not signed in. Press Enter in the terminal running npm run web to open a new one.");
    throw new Error("the page has no session");
  }
  place = { page: stream.headers.get("X-Flow-Page") ?? "", firstChannel: Number(stream.headers.get("X-Flow-Channels")) };
  void follow(stream.body.getReader(), place.page);
  return place;
}

async function follow(stream: ReadableStreamDefaultReader<Uint8Array>, page: string): Promise<void> {
  const read = frameReader();
  try {
    for (let part = await stream.read(); !part.done; part = await stream.read()) read(part.value).forEach(receive);
  } catch (error) {
    console.warn("FLOW stopped answering", error);
  }
  if (!isReplaced) await comeBack(page);
}

async function comeBack(page: string): Promise<void> {
  loseConnection();
  say("The connection to FLOW ended. The page reloads when FLOW answers.");
  let status = await askToReturn(page);
  while (status === undefined) {
    await new Promise((resolve) => setTimeout(resolve, RETRY));
    status = await askToReturn(page);
  }
  if (status === REPLACED) return leave();
  reloadAs(page);
}

const askToReturn = (page: string) => post("/api/return", "", { "X-Flow-Page": page }).then((answer) => answer.status, () => undefined);

function reloadAs(page: string): void {
  window.name = `${window.name.split(" ")[0]} ${page}`;
  location.reload();
}

function leave(): void {
  isReplaced = true;
  loseConnection();
  say("FLOW is open in another window.", { label: "Use FLOW here", run: () => location.reload() });
}

function receive({ kind, id, index, payload }: Frame): void {
  const message = kind === KIND.channelBytes || kind === KIND.answerBytes ? payload.buffer : JSON.parse(text.decode(payload));
  if (kind === KIND.page) return obey(message);
  if (kind === KIND.channelJson || kind === KIND.channelBytes) return channels.get(id % MOST_CHANNELS)?.(index, message);
  const call = take(id);
  if (kind === KIND.failure) call?.reject(message);
  else call?.resolve(message);
}

function obey(event: PageEvent): void {
  if (event.type === "reload") reloadAs(place?.page ?? UNSEATED);
  if (event.type === "style") refreshStyle();
  if (event.type === "problem") say(event.text);
  if (event.type === "replaced") leave();
}

function refreshStyle(): void {
  const old = document.querySelector<HTMLLinkElement>('link[rel="stylesheet"]');
  if (!old) return;
  const fresh = old.cloneNode() as HTMLLinkElement;
  fresh.href = `app.css?at=${Date.now()}`;
  fresh.onload = () => old.remove();
  old.after(fresh);
}
