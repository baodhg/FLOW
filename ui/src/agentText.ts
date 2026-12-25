const LOCAL = ["local", "tại máy"];
const PASTE_START = "\x1b[200~";
const PASTE_END = "\x1b[201~";

export function runningTime(seconds: number): string {
  const two = (value: number) => String(value).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return hours > 0 ? `${hours}:${two(minutes % 60)}:${two(seconds % 60)}` : `${minutes}:${two(seconds % 60)}`;
}

export const providerLabel = (provider: string): string => (LOCAL.includes(provider.trim().toLocaleLowerCase("vi")) ? "Chạy tại máy" : `Gửi mã tới ${provider}`);

export function agentName(agent: string, taken: string[]): string {
  const stem = agent.replace(/[^A-Za-z0-9_-]+/g, "-").replace(/^-+|-+$/g, "") || "agent";
  const used = new Set(taken.map((name) => name.split("/").at(-1)));
  let number = 1;
  while (used.has(`${stem}-${number}`)) number += 1;
  return `${stem}-${number}`;
}

export function pastedText(text: string): string {
  const plain = text.replace(/\r\n?/g, "\n").replace(/[^\P{Cc}\n\t]/gu, "");
  return `${PASTE_START}${plain}${PASTE_END}`;
}
