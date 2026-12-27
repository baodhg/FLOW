import type { RecoveryAdvice } from "./core";

const LOCAL = ["local", "tại máy"];
export const PATH_PROBLEM = "Không đọc được PATH của shell đăng nhập, đang dùng PATH hiện có";
const PASTE_START = "\x1b[200~";
const PASTE_END = "\x1b[201~";

export function runningTime(seconds: number): string {
  const two = (value: number) => String(value).padStart(2, "0");
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return hours > 0 ? `${hours}:${two(minutes % 60)}:${two(seconds % 60)}` : `${minutes}:${two(seconds % 60)}`;
}

export const isCloudProvider = (provider: string): boolean => !LOCAL.includes(provider.trim().toLocaleLowerCase("vi"));

export const providerLabel = (provider: string): string => (isCloudProvider(provider) ? `Gửi mã tới ${provider}` : "Chạy tại máy");

export const agentNote = ({ program_found }: { program_found: boolean }): string | undefined => (program_found ? undefined : "Không tìm thấy chương trình trong PATH");

export function agentName(agent: string, taken: string[]): string {
  const stem = agent.replace(/[^A-Za-z0-9_-]+/g, "-").replace(/^-+|-+$/g, "") || "agent";
  const used = new Set(taken.map((name) => name.split("/").at(-1)));
  let number = 1;
  while (used.has(`${stem}-${number}`)) number += 1;
  return `${stem}-${number}`;
}

export const takenBranch = (message: string): string | undefined => /^branch (\S+) already exists$/.exec(message)?.[1];

export function pastedText(text: string): string {
  const plain = text.replace(/\r\n?/g, "\n").replace(/[^\P{Cc}\n\t]/gu, "");
  return `${PASTE_START}${plain}${PASTE_END}`;
}

export function launchAdvice(code: string, recovery: RecoveryAdvice | undefined, failedAt: number, now: number) {
  if (!recovery) return;
  const temporary = code === "model_loading" || code === "model_unreachable";
  const delay = recovery.retry_delays_seconds[0];
  const retry = temporary && recovery.action === "retry_launch" && delay !== undefined && Number.isSafeInteger(delay) && delay >= 0;
  const seconds = retry ? Math.max(0, Math.ceil((failedAt + delay * 1000 - now) / 1000)) : undefined;
  const inspect = recovery.action === "inspect_session" || recovery.action === "review_failure";
  const title = inspect ? "Kiểm tra phiên trước khi tiếp tục"
    : !temporary ? "Kiểm tra cấu hình agent"
    : !retry ? "Đã hết lượt thử"
    : code === "model_loading" ? "Model đang tải" : "Không kết nối được model";
  return { title, seconds, confirm: recovery.requires_confirmation, changeModel: temporary && !inspect };
}

export function codeFence(content: string): string {
  let longest = 2;
  let run = 0;
  for (const char of content) {
    run = char === "`" ? run + 1 : 0;
    if (run > longest) longest = run;
  }
  return "`".repeat(longest + 1);
}
