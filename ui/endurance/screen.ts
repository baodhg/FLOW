import xterm from "@xterm/xterm";

export const ROWS = 30;
export const COLUMNS = 110;
const KEPT_LINES = 500;

export class Screen {
  readonly #terminal = new xterm.Terminal({ rows: ROWS, cols: COLUMNS, scrollback: KEPT_LINES, allowProposedApi: true });

  write(bytes: Uint8Array): void {
    this.#terminal.write(bytes);
  }

  text(): string {
    const { active } = this.#terminal.buffer;
    return Array.from({ length: active.length }, (_, line) => active.getLine(line)?.translateToString(true) ?? "").join("\n");
  }
}
