import type { AskCitation, AskEvent, AskReport, AskStep } from "../../src/ask.ts";
import source from "../../../src/workspace.rs";

type Handler = (input: Record<string, unknown>) => unknown;

const PATH = "src/workspace.rs";
const lines = source.split("\n");
export const askSource = (path: string): string[] | undefined => (path.endsWith(PATH) ? lines : undefined);

const cite = (needle: string, length = 1): AskCitation => {
  const at = lines.findIndex((line) => line.includes(needle));
  if (at < 0) throw new Error(`preview source has no ${needle}`);
  return { path: PATH, start_line: at + 1, end_line: at + length, quote: lines.slice(at, at + length).join("\n") };
};

const STEPS: AskStep[] = [
  { tool: "search", target: "redact secret value line" },
  { tool: "outline", target: PATH },
  { tool: "read", target: `${PATH}:863-921` },
  { tool: "grep", target: "REDACTED" },
  { tool: "answer", target: "" },
  { tool: "check", target: "" },
];

const base: AskReport = {
  status: "answered",
  statements: [],
  missing: [],
  limits: [],
  read_steps: 4,
  tool_errors: 0,
  omitted_results: 3,
  shortened_lines: 0,
  unverified: [],
  unverified_reasons: [],
  sources: [`${PATH}:15-24`, `${PATH}:829-858`, `${PATH}:863-921`],
  searched: ["redact secret value line", "REDACTED"],
  model: { name: "Qwen3.6-35B-A3B-UD-IQ4_XS.gguf", runtime: "b6800" },
};

const answered = (): AskReport => ({
  ...base,
  statements: [
    { text: "Hàm redact_with_shell đi qua từng dòng và thay cả dòng bằng nhãn che khi dòng đó giống bí mật.", citations: [cite("fn redact_with_shell", 5), cite("REDACTED.to_owned()")] },
    { text: "Các dòng nằm trong khối khoá riêng cũng bị che, tính từ dòng BEGIN PRIVATE KEY.", citations: [cite("let key_starts = line.contains", 1)] },
    { text: "Nhãn thay thế là chuỗi [redacted].", citations: [cite("pub const REDACTED")] },
  ],
  unverified: ["Tệp .env luôn bị bỏ qua trước khi tới bước che."],
  unverified_reasons: [["unsupported_claim"]],
});

const partial = (): AskReport => ({ ...answered(), statements: answered().statements.slice(0, 1), missing: ["Nơi số dòng bị che được đếm và hiện ra"], limits: ["read_limit"], unverified: [], unverified_reasons: [] });

const active = new Map<string, () => void>();

export const handlers: Record<string, Handler> = {
  ask_stream: ({ request, output }) => {
    const { query_id, question, harness } = request as { query_id: string; question: string; harness: boolean };
    const channel = output as { onmessage: (event: AskEvent) => void };
    const text = question.toLowerCase();
    if (text.includes("model tắt")) throw { error: { code: "model_unreachable", message: "cannot reach the model server at http://127.0.0.1:8080", hint: null, causes: ["connection refused"] }, meta: { request_id: "preview" } };
    const report = text.includes("thanh toán") ? { ...base, status: "insufficient" as const, sources: [`${PATH}:15-24`], omitted_results: 0 } : text.includes("đếm") ? partial() : answered();
    const pace = text.includes("chậm") ? 4000 : 900;
    return new Promise<null>((resolve) => {
      const timers = STEPS.map((step, index) => setTimeout(() => channel.onmessage({ kind: "step", step }), index * pace));
      timers.push(
        setTimeout(() => {
          active.delete(query_id);
          channel.onmessage({ kind: "complete", answer: { data: report, meta: { request_id: query_id, generated_at: new Date().toISOString(), duration_ms: STEPS.length * pace }, warnings: harness ? [] : [{ code: "harness_failed", message: "project rules are not included, turned off in settings" }] }, project: harness ? { rules: 2, plans: 0, memory: 5 } : { rules: 0, plans: 0, memory: 0 } });
          resolve(null);
        }, STEPS.length * pace),
      );
      active.set(query_id, () => {
        timers.forEach(clearTimeout);
        channel.onmessage({ kind: "cancelled" });
        resolve(null);
      });
    });
  },
  model_state: ({ server }) => {
    const port = String(server).split(":").at(-1);
    if (port === "8081") return { state: "loading" };
    if (port === "8082") return { state: "unreachable", reason: "io: Connection refused" };
    if (port === "8083") return { state: "failed", reason: "model server answered 500 for health" };
    return { state: "ready" };
  },
  cancel_ask: ({ query_id }) => {
    active.get(String(query_id))?.();
    active.delete(String(query_id));
    return null;
  },
};
