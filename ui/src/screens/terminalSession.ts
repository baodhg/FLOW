import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import type { ITheme } from "@xterm/xterm";
import { acknowledgeTerminal, attachAgent, closeTerminal, openTerminal, resizeTerminal, setTerminalShown, toFailure, writeTerminal } from "../core";
import type { Failure, TerminalEvent, TerminalSize } from "../core";
import { orderedInput, startsAgain } from "../terminalInput";
import { exitLine, failureLine } from "../terminalText";

export const SCROLLBACK_LINES = 5000;
export const HISTORY_BYTES = 1024 * 1024;
const ACKNOWLEDGE_BYTES = 64 * 1024;
const HIDE_CURSOR = "\x1b[?25l";
const LEAVE_ALTERNATE_SCREEN = "\x1b[?1049l";
const FONT = '"JetBrains Mono", monospace';

const LIGHT_COLORS: ITheme = {
  black: "#0e1013",
  red: "#a3152a",
  green: "#11663a",
  yellow: "#7a4d00",
  blue: "#2f4bff",
  magenta: "#86238f",
  cyan: "#0b6272",
  white: "#555c66",
  brightBlack: "#555c66",
  brightRed: "#b8203a",
  brightGreen: "#177246",
  brightYellow: "#865600",
  brightBlue: "#4059ff",
  brightMagenta: "#9a34a3",
  brightCyan: "#126d7e",
  brightWhite: "#0e1013",
};

const DARK_COLORS: ITheme = {
  black: "#59606b",
  red: "#ff9ba9",
  green: "#86dfa7",
  yellow: "#f0c674",
  blue: "#a9baff",
  magenta: "#e3a8ec",
  cyan: "#8ad7e6",
  white: "#d3d7dc",
  brightBlack: "#a6abb5",
  brightRed: "#ffb8c2",
  brightGreen: "#a8ecc1",
  brightYellow: "#ffdc99",
  brightBlue: "#c5d0ff",
  brightMagenta: "#efc4f5",
  brightCyan: "#b0e8f3",
  brightWhite: "#ffffff",
};

export interface SessionPlace {
  root: string;
  path: string;
}

interface Connection {
  open: (size: TerminalSize, onMessage: (message: ArrayBuffer | TerminalEvent) => void) => Promise<number>;
  close: (id: number) => Promise<unknown>;
  keepsOutput: boolean;
}

export const shellConnection = (path: string, pane: string): Connection => ({ open: (size, onMessage) => openTerminal(path, pane, size, onMessage), close: closeTerminal, keepsOutput: false });

export const agentConnection = (id: number): Connection => ({
  open: async (_, onMessage) => {
    await attachAgent(id, onMessage);
    return id;
  },
  close: async () => undefined,
  keepsOutput: true,
});

export interface SessionState {
  status: "starting" | "running" | "exited" | "failed";
  process: string;
  code: number | null;
  signal: string | null;
  discardedBytes: number;
  hasTrimmedLines: boolean;
  failure?: Failure;
}

const STARTING: SessionState = { status: "starting", process: "terminal", code: null, signal: null, discardedBytes: 0, hasTrimmedLines: false };

export class TerminalSession {
  readonly host = document.createElement("div");
  readonly place: SessionPlace;
  onStartAgain: () => void = () => undefined;
  private state = STARTING;
  private readonly terminal: Terminal;
  private readonly fitter = new FitAddon();
  private readonly watchers = new Set<() => void>();
  private readonly observer: ResizeObserver;
  private readonly input: (text: string) => void;
  private readonly resize: (change: string) => void;
  private id: number | undefined;
  private announceOpen: () => void = () => undefined;
  private readonly opened = new Promise<void>((resolve) => (this.announceOpen = resolve));
  private readonly connection: Connection;
  private readonly mirrors = new Set<Terminal>();
  private history: Uint8Array[] = [];
  private historyBytes = 0;
  private keptBytes = 0;
  private appearance = { theme: "light", fontSize: 0 };
  private hasStarted = false;
  private isDisplayed = false;
  private wantsFocus = false;
  private isDisposed = false;
  private unacknowledged = 0;
  private isToldShown = true;

  constructor(place: SessionPlace, fontSize: number, connection: Connection) {
    this.place = place;
    this.connection = connection;
    this.host.className = "terminal-host";
    this.terminal = new Terminal({
      fontFamily: FONT,
      fontSize,
      lineHeight: 1.25,
      scrollback: SCROLLBACK_LINES,
      cursorBlink: false,
      minimumContrastRatio: 4.5,
      linkHandler: { activate: () => undefined },
    });
    this.terminal.loadAddon(this.fitter);
    const onFailure = (reason: unknown) => this.fail(reason);
    this.input = orderedInput((text) => this.whenOpen((id) => writeTerminal(id, text)), onFailure);
    this.resize = orderedInput(() => this.whenOpen((id) => resizeTerminal(id, this.size())), onFailure);
    this.terminal.onData(this.input);
    this.terminal.onResize(({ cols, rows }) => {
      this.resize("resize");
      for (const mirror of this.mirrors) mirror.resize(cols, rows);
    });
    this.terminal.onLineFeed(() => {
      if (!this.state.hasTrimmedLines && this.terminal.buffer.normal.length >= SCROLLBACK_LINES + this.terminal.rows) this.update({ hasTrimmedLines: true });
    });
    this.terminal.attachCustomKeyEventHandler((event) => {
      if (isAppShortcut(event)) return false;
      if (!this.hasEnded() || event.type !== "keydown" || !startsAgain(event)) return true;
      event.preventDefault();
      this.onStartAgain();
      return false;
    });
    this.host.addEventListener("keydown", (event) => {
      if (event.ctrlKey && !isAppShortcut(event)) event.stopPropagation();
    });
    this.observer = new ResizeObserver(() => {
      this.fit();
      this.tellShown();
    });
    document.addEventListener("visibilitychange", this.tellShown);
  }

  attach(parent: HTMLElement) {
    parent.append(this.host);
    this.applyAppearance();
    this.observer.observe(this.host);
    if (this.isDisplayed) return this.fit();
    this.isDisplayed = true;
    void this.display();
  }

  mirrorInto(parent: HTMLElement): () => void {
    const { theme, fontSize } = this.terminal.options;
    const mirror = new Terminal({ fontFamily: FONT, fontSize, lineHeight: 1.25, scrollback: SCROLLBACK_LINES, minimumContrastRatio: 4.5, disableStdin: true, cursorInactiveStyle: "none", theme, cols: this.terminal.cols, rows: this.terminal.rows, linkHandler: { activate: () => undefined } });
    mirror.open(parent);
    mirror.attachCustomKeyEventHandler(() => false);
    for (const bytes of this.history) mirror.write(bytes);
    this.mirrors.add(mirror);
    this.tellShown();
    this.applyAppearance();
    void this.connect();
    return () => {
      this.mirrors.delete(mirror);
      this.tellShown();
      mirror.dispose();
    };
  }

  forgottenBytes = () => this.historyBytes - this.keptBytes;

  selectedText = (): string => this.terminal.getSelection() || [...this.mirrors].map((mirror) => mirror.getSelection()).find((text) => text.length > 0) || "";

  detach(parent: HTMLElement) {
    if (this.host.parentElement === parent) this.host.remove();
  }

  focus() {
    this.wantsFocus = true;
    this.terminal.focus();
  }

  setAppearance(theme: string, fontSize: number) {
    this.appearance = { theme, fontSize };
    if (this.host.isConnected || this.mirrors.size > 0) this.applyAppearance();
  }

  private applyAppearance() {
    const { theme, fontSize } = this.appearance;
    const source = this.host.isConnected ? this.host : [...this.mirrors][0]?.element;
    if (!source || fontSize === 0) return;
    const styles = getComputedStyle(source);
    const token = (name: string) => styles.getPropertyValue(name).trim();
    const ink = token("--fl-ink");
    this.terminal.options.theme = {
      ...(theme === "dark" ? DARK_COLORS : LIGHT_COLORS),
      background: token("--fl-sunken"),
      foreground: ink,
      cursor: ink,
      cursorAccent: token("--fl-sunken"),
      selectionBackground: `${ink}33`,
      scrollbarSliderBackground: `${ink}26`,
      scrollbarSliderHoverBackground: `${ink}40`,
      scrollbarSliderActiveBackground: `${ink}59`,
    };
    for (const mirror of this.mirrors) {
      mirror.options.theme = this.terminal.options.theme;
      mirror.options.fontSize = fontSize;
    }
    if (this.terminal.options.fontSize !== fontSize) {
      this.terminal.options.fontSize = fontSize;
      this.fit();
    }
  }

  hasEnded() {
    return this.state.status === "exited" || this.state.status === "failed";
  }

  printLast(line: string) {
    this.terminal.options.disableStdin = true;
    this.terminal.write("", () => {
      if (this.isDisposed) return;
      this.terminal.write(this.terminal.buffer.active.type === "alternate" ? LEAVE_ALTERNATE_SCREEN : "", () => {
        if (this.isDisposed) return;
        this.terminal.write(`${this.terminal.buffer.active.cursorX > 0 ? "\r\n" : ""}${line}${HIDE_CURSOR}`);
      });
    });
  }

  snapshot = () => this.state;

  watch = (notify: () => void) => {
    this.watchers.add(notify);
    return () => this.watchers.delete(notify);
  };

  dispose() {
    if (this.isDisposed) return;
    this.isDisposed = true;
    this.observer.disconnect();
    document.removeEventListener("visibilitychange", this.tellShown);
    this.host.remove();
    this.mirrors.forEach((mirror) => mirror.dispose());
    this.terminal.dispose();
    if (this.id !== undefined) void this.close(this.id);
  }

  private async display() {
    await document.fonts.load(`${this.terminal.options.fontSize}px ${FONT}`);
    if (this.isDisposed) return;
    this.terminal.open(this.host);
    this.fit();
    if (this.wantsFocus) this.terminal.focus();
    await this.connect();
  }

  private async connect() {
    if (this.hasStarted) return;
    this.hasStarted = true;
    try {
      const id = await this.connection.open(this.size(), (message) => this.receive(message));
      this.id = id;
      this.announceOpen();
      if (this.isDisposed) return void this.close(id);
      if (this.state.status === "starting") this.update({ status: "running" });
      this.resize("resize");
      this.acknowledge(0);
      this.tellShown();
    } catch (reason) {
      this.fail(reason);
    }
  }

  private receive(message: ArrayBuffer | TerminalEvent) {
    if (this.isDisposed) return;
    if (message instanceof ArrayBuffer) {
      const bytes = new Uint8Array(message);
      this.terminal.write(bytes, () => this.acknowledge(bytes.length));
      if (this.connection.keepsOutput) this.remember(bytes);
      for (const mirror of this.mirrors) mirror.write(bytes);
    } else if (message.kind === "discarded") {
      this.update({ discardedBytes: message.bytes });
    } else if (message.kind === "foreground") {
      this.update({ process: message.process });
    } else {
      this.id = undefined;
      this.printLast(exitLine(message.code, message.signal));
      this.update({ status: "exited", code: message.code, signal: message.signal });
    }
  }

  private remember(bytes: Uint8Array) {
    this.history.push(bytes);
    this.historyBytes += bytes.length;
    this.keptBytes += bytes.length;
    while (this.keptBytes > HISTORY_BYTES && this.history.length > 1) this.keptBytes -= this.history.shift()!.length;
  }

  private acknowledge(bytes: number) {
    this.unacknowledged += bytes;
    if (this.id === undefined || this.unacknowledged < ACKNOWLEDGE_BYTES) return;
    const read = this.unacknowledged;
    this.unacknowledged = 0;
    acknowledgeTerminal(this.id, read).catch((reason: unknown) => this.fail(reason));
  }

  private readonly tellShown = () => {
    const isShown = !document.hidden && (this.host.clientWidth > 0 || this.mirrors.size > 0);
    if (this.id === undefined || isShown === this.isToldShown) return;
    this.isToldShown = isShown;
    setTerminalShown(this.id, isShown).catch((reason: unknown) => console.error("cannot say whether the terminal is shown", reason));
  };

  private async whenOpen(send: (id: number) => Promise<unknown>) {
    await this.opened;
    if (this.id !== undefined) await send(this.id);
  }

  private async close(id: number) {
    try {
      await this.connection.close(id);
    } catch (reason) {
      console.error("cannot close the terminal", reason);
    }
  }

  private fail(reason: unknown) {
    if (this.isDisposed || this.hasEnded()) return;
    const failure = toFailure(reason);
    this.printLast(failureLine(failure.error.message, failure.error.causes));
    this.update({ status: "failed", failure });
  }

  private fit() {
    if (this.terminal.element && this.host.clientWidth > 0 && this.host.clientHeight > 0) this.fitter.fit();
  }

  private size() {
    return { rows: this.terminal.rows, columns: this.terminal.cols };
  }

  private update(change: Partial<SessionState>) {
    this.state = { ...this.state, ...change };
    for (const notify of this.watchers) notify();
  }
}

function isAppShortcut(event: KeyboardEvent): boolean {
  return event.ctrlKey && (event.code === "Backquote" || (event.shiftKey && event.code === "KeyG"));
}
