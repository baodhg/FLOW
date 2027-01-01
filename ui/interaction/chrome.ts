import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";

const PROGRAMS = ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Chromium.app/Contents/MacOS/Chromium", "/usr/bin/google-chrome"];
const PATIENCE = 15_000;
const STEP = 50;
const SHIFT = 8;
const MODIFIERS: Record<string, number> = { Alt: 1, Control: 2, Meta: 4, Shift: SHIFT };
const KEYS: Record<string, { code: string; number: number; text?: string }> = {
  Enter: { code: "Enter", number: 13, text: "\r" },
  Escape: { code: "Escape", number: 27 },
  Tab: { code: "Tab", number: 9 },
  ArrowDown: { code: "ArrowDown", number: 40 },
  ArrowUp: { code: "ArrowUp", number: 38 },
  "\\": { code: "Backslash", number: 220, text: "\\" },
  " ": { code: "Space", number: 32, text: " " },
};

type Answer = { id?: number; method?: string; params?: Record<string, any>; result?: any; error?: { message: string } };

const pause = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

export class Chrome {
  readonly problems: string[] = [];
  #socket: WebSocket;
  #waiting = new Map<number, { resolve: (value: any) => void; reject: (reason: Error) => void }>();
  #last = 0;
  #stop: () => Promise<void>;

  private constructor(socket: WebSocket, stop: () => Promise<void>) {
    this.#socket = socket;
    this.#stop = stop;
    socket.onmessage = ({ data }) => this.#take(JSON.parse(data));
    socket.onclose = () => this.#waiting.forEach(({ reject }) => reject(new Error("Chrome closed the connection")));
  }

  static async open(url: string, before?: string): Promise<Chrome> {
    const program = process.env.FLOW_CHROME ?? PROGRAMS.find(existsSync);
    if (!program) throw new Error("Chrome was not found; install it or set FLOW_CHROME to its program");
    const profile = mkdtempSync("/tmp/flow-chrome-");
    const child = spawn(program, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--window-size=1440,900", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-background-networking", "--disable-sync", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
    const stop = async () => {
      const ended = new Promise((resolve) => child.once("exit", resolve));
      if (child.exitCode === null && child.signalCode === null) {
        child.kill();
        await ended;
      }
      rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    };
    try {
      const address = await new Promise<string>((resolve, reject) => {
        let text = "";
        child.stderr.on("data", (data) => {
          const found = /ws:\/\/\S+/.exec((text += data));
          if (found) resolve(found[0]);
        });
        child.once("error", reject);
        child.once("exit", (code) => reject(new Error(`Chrome stopped with ${code}\n${text}`)));
      });
      const pages = (await (await fetch(`http://${new URL(address).host}/json`)).json()) as { type: string; webSocketDebuggerUrl: string }[];
      const socket = new WebSocket(pages.find(({ type }) => type === "page")!.webSocketDebuggerUrl);
      await new Promise<void>((resolve, reject) => {
        socket.onopen = () => resolve();
        socket.onerror = () => reject(new Error("cannot connect to Chrome"));
      });
      const chrome = new Chrome(socket, stop);
      for (const domain of ["Page", "Runtime", "Log"]) await chrome.send(`${domain}.enable`);
      if (before) await chrome.send("Page.addScriptToEvaluateOnNewDocument", { source: before });
      await chrome.send("Page.navigate", { url });
      return chrome;
    } catch (error) {
      await stop();
      throw error;
    }
  }

  send(method: string, params: object = {}): Promise<any> {
    const id = (this.#last += 1);
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve, reject });
      this.#socket.send(JSON.stringify({ id, method, params }));
    });
  }

  #take({ id, method, params, result, error }: Answer) {
    if (id !== undefined) {
      const waiting = this.#waiting.get(id);
      this.#waiting.delete(id);
      return error ? waiting?.reject(new Error(error.message)) : waiting?.resolve(result);
    }
    if (method === "Runtime.exceptionThrown") this.problems.push(`page error: ${params!.exceptionDetails.exception?.description ?? params!.exceptionDetails.text}`);
    if (method === "Runtime.consoleAPICalled" && params!.type === "error") this.problems.push(`console error: ${params!.args.map((argument: any) => argument.value ?? argument.description).join(" ")}`);
    if (method === "Log.entryAdded" && params!.entry.level === "error") this.problems.push(`browser error: ${params!.entry.text} ${params!.entry.url ?? ""}`);
  }

  async evaluate<T>(expression: string): Promise<T> {
    const { result, exceptionDetails } = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  }

  async until<T>(what: string, expression: string, patience = PATIENCE): Promise<T> {
    const end = Date.now() + patience;
    let problem = "";
    while (Date.now() < end) {
      try {
        const value = await this.evaluate<T>(`((found) => (found instanceof Node ? true : found))(${expression})`);
        if (value) return value;
      } catch (error) {
        problem = String(error);
      }
      await pause(STEP);
    }
    const shown = await this.evaluate<string>("document.body.innerText").catch(() => "");
    throw new Error(`waited ${patience} ms for ${what}\n${problem}\n${shown.slice(0, 1500)}`);
  }

  async press(combination: string): Promise<void> {
    const names = combination === "+" ? ["+"] : combination.split("+");
    const key = names.pop()!;
    const modifiers = names.reduce((sum, name) => sum + MODIFIERS[name]!, 0);
    const known = KEYS[key] ?? { code: /[0-9]/.test(key) ? `Digit${key}` : `Key${key.toUpperCase()}`, number: key.toUpperCase().charCodeAt(0), text: key };
    const isPlain = (modifiers & ~SHIFT) === 0;
    const event = { key: modifiers & SHIFT && key.length === 1 ? key.toUpperCase() : key, code: known.code, windowsVirtualKeyCode: known.number, modifiers };
    await this.send("Input.dispatchKeyEvent", { type: isPlain && known.text ? "keyDown" : "rawKeyDown", ...event, ...(isPlain && known.text ? { text: known.text } : {}) });
    await this.send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
  }

  async type(text: string): Promise<void> {
    await this.send("Input.insertText", { text });
  }

  async shot(path: string): Promise<void> {
    writeFileSync(path, Buffer.from((await this.send("Page.captureScreenshot", { format: "png" })).data, "base64"));
  }

  async close(): Promise<void> {
    this.#socket.onclose = null;
    this.#socket.close();
    await this.#stop();
  }
}
