import { KIND, frameReader, inOrder, type Frame } from "../web/frames.ts";

const MOST_CHANNELS = 65536;
const ANSWER_LIMIT = 60_000;
const text = new TextDecoder();

type Call = { resolve: (value: any) => void; reject: (reason: Error) => void };
type Receive = (message: any) => void;

export class CorePage {
  readonly #address: string;
  readonly #session: string;
  readonly #calls = new Map<number, Call>();
  readonly #channels = new Map<number, (index: number, message: unknown) => void>();
  readonly #stream = new AbortController();
  #page = "new";
  #firstChannel = 0;
  #last = 0;

  private constructor(port: number, session: string) {
    this.#address = `http://127.0.0.1:${port}`;
    this.#session = session;
  }

  static async open(port: number, session: string): Promise<CorePage> {
    const page = new CorePage(port, session);
    const stream = await page.#post("/api/stream", "", {}, page.#stream.signal);
    if (!stream.ok || !stream.body) throw new Error(`FLOW refused the page: ${stream.status}`);
    page.#page = stream.headers.get("X-Flow-Page") ?? "";
    page.#firstChannel = Number(stream.headers.get("X-Flow-Channels"));
    void page.#follow(stream.body.getReader());
    return page;
  }

  async call<Output = unknown>(command: string, input: object = {}): Promise<Output> {
    const call = (this.#last += 1);
    let late: NodeJS.Timeout | undefined;
    const answer = new Promise<Output>((resolve, reject) => {
      this.#calls.set(call, { resolve, reject });
      late = setTimeout(() => reject(new Error(`${command} had no answer after ${ANSWER_LIMIT} ms`)), ANSWER_LIMIT);
    });
    answer.catch(() => undefined);
    try {
      const sent = await this.#post("/api/invoke", JSON.stringify(input), { "X-Flow-Command": command, "X-Flow-Call": String(call) });
      if (!sent.ok) throw new Error(`FLOW refused ${command}: ${sent.status}`);
      return await answer;
    } finally {
      clearTimeout(late);
      this.#calls.delete(call);
    }
  }

  channel(receive: Receive): string {
    const id = (this.#last += 1);
    this.#channels.set(id, inOrder(receive));
    return `__CHANNEL__:${this.#firstChannel + id}`;
  }

  close(): void {
    this.#stream.abort();
  }

  #post(path: string, body: string, headers: Record<string, string> = {}, signal?: AbortSignal): Promise<Response> {
    return fetch(this.#address + path, { method: "POST", body, signal, headers: { Origin: this.#address, "X-Flow-Session": this.#session, "X-Flow-Page": this.#page, ...headers } });
  }

  async #follow(stream: ReadableStreamDefaultReader<Uint8Array>): Promise<void> {
    const read = frameReader();
    let reason = "the stream ended";
    try {
      for (let part = await stream.read(); !part.done; part = await stream.read()) read(part.value).forEach((frame) => this.#receive(frame));
    } catch (error) {
      reason = String(error);
    }
    for (const { reject } of this.#calls.values()) reject(new Error(`FLOW left before it answered: ${reason}`));
  }

  #receive({ kind, id, index, payload }: Frame): void {
    if (kind === KIND.page) return;
    const message = kind === KIND.channelBytes || kind === KIND.answerBytes ? payload : JSON.parse(text.decode(payload));
    if (kind === KIND.channelJson || kind === KIND.channelBytes) return this.#channels.get(id % MOST_CHANNELS)?.(index, message);
    if (kind === KIND.failure) this.#calls.get(id)?.reject(new Error(JSON.stringify(message)));
    else this.#calls.get(id)?.resolve(message);
  }
}
