import type { AgentSession, PastSession, PastSessionList, PastSessionPage, PastTurn, SkippedTranscript, Success } from "../../src/core.ts";
import { fold } from "../../src/kit/fold.ts";

type Handler = (input: Record<string, unknown>) => unknown;
type Line = [speaker: PastTurn["speaker"], text: string];

interface Transcript extends Omit<PastSession, "excerpt" | "worktree"> {
  lines: Line[];
  redacted: number;
}

const FLOW = "/preview/flow";
const ACTIVITY = "/preview/worktrees/activity-panel";
const PROBE = "/preview/worktrees/model-probe";
const REMOVED = "/preview/worktrees/old-search";
const FLOW_FOLDERS = [FLOW, ACTIVITY, PROBE, REMOVED];
const SHOWN_TURNS = 2;
const EXCERPT = 90;

const SOURCES = { claude: "~/.claude/projects", codex: "~/.codex/sessions" } as const;
const PROVIDERS = { claude: "Anthropic", codex: "OpenAI" } as const;

const ago = (days: number, hour: number, minute: number): number => {
  const now = new Date();
  if (days === 0) return Math.max(new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime(), now.getTime() - (hour * 60 + minute) * 60_000);
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() - days, hour, minute).getTime();
};

const transcript = (id: string, agent: keyof typeof SOURCES, folder: string, branch: string | null, last_active_at: number, turns: number, title: string, lines: Line[], redacted = 0): Transcript => ({
  id,
  agent,
  provider: PROVIDERS[agent],
  title,
  folder,
  folder_exists: folder !== REMOVED,
  branch,
  last_active_at,
  turns,
  lines,
  redacted,
});

const TRANSCRIPTS: Transcript[] = [
  transcript("5b1c7e02", "claude", ACTIVITY, "feat/activity-panel", ago(0, 0, 12), 24, "Gom phiên agent theo trạng thái ở thanh bên", [
    ["user", "Nhóm rỗng thì đừng hiện tiêu đề."],
    ["agent", "Đã lọc nhóm rỗng trong groupByState. Test \"bỏ nhóm rỗng\" đỏ trước, giờ đã xanh."],
    ["user", "Phiên lỗi phải đứng trên phiên đang chạy."],
    ["agent", "Thứ tự mới: Đang chờ, Lỗi, Đang chạy, Đã dừng, Đã xong.\n\nĐã sửa:\n- ui/src/activity.ts\n- ui/src/activity.test.ts"],
    ["user", "Còn chấm cam ở nút Agent thì sao?"],
    ["agent", "Chấm hiện khi có phiên đang chờ hoặc lỗi. Chưa thử ở giao diện tối."],
  ]),
  transcript("01998f3a", "codex", PROBE, "feat/agent-model-catalog", ago(0, 1, 47), 11, "Đọc danh sách model từ codex mà không gọi mạng", [
    ["user", "Danh sách model của codex lấy từ đâu?"],
    ["agent", "Từ tệp cache cục bộ. Không có tệp thì trả lỗi kèm đường dẫn, không trả danh sách rỗng."],
    ["user", "Thêm test cho trường hợp tệp hỏng."],
    ["agent", "Đã thêm test ở desk/src/model_catalog.rs. Lỗi nêu dòng JSON bị hỏng."],
  ], 2),
  transcript("c40d91aa", "claude", FLOW, "main", ago(1, 21, 40), 38, "Vì sao git chạy lại liên tục khi không có gì đổi?", [
    ["user", "CPU vẫn 12% khi để yên."],
    ["agent", "watch_branches chạy git status mỗi giây cho từng cây, kể cả khi reflog không đổi."],
    ["user", "Đo lại sau khi sửa."],
    ["agent", "Chưa đo trên máy thật. Trong test, số lần gọi git giảm từ 30 xuống 2 trong 10 giây."],
  ]),
  transcript("0199712c", "codex", ACTIVITY, "feat/activity-panel", ago(1, 15, 12), 7, "Soát nhãn \"Gửi mã tới …\" ở mọi nơi có agent trên mây", [
    ["user", "Kiểm theo ADR-0014."],
    ["agent", "Nhãn có ở cây worktree, bảng tạo phiên và đầu tab. Không thấy chỗ nào thiếu."],
  ]),
  transcript("9e27ab10", "claude", REMOVED, "feat/old-search", ago(1, 10, 5), 52, "Thử tìm mã bằng chỉ mục trigram", [
    ["user", "So với quét thẳng thì nhanh hơn bao nhiêu?"],
    ["agent", "Bản thử nhanh hơn ở repo lớn nhưng tốn bộ nhớ. Số đo nằm trong nhánh này."],
    ["user", "Dừng ở đây, giữ cách quét thẳng."],
    ["agent", "Đã ghi kết luận vào mô tả nhánh. Không gộp."],
  ]),
  transcript("77f0d3be", "claude", FLOW, "feat/redact-env", ago(4, 17, 33), 19, "Che giá trị trong tệp .env khi đọc", [
    ["user", "Giá trị nhiều dòng thì sao?"],
    ["agent", "Che tới dấu nháy đóng. Số dòng bị che được trả trong redacted_lines."],
  ], 5),
  transcript("01994be7", "codex", REMOVED, "feat/old-search", ago(6, 9, 48), 15, "Viết test cho truy vấn regex sai cú pháp", [
    ["user", "Lỗi phải chỉ ra vị trí sai."],
    ["agent", "Thông điệp có cột bị lỗi, ví dụ: unclosed group at column 7."],
  ]),
  transcript("2ad86c55", "claude", PROBE, "feat/agent-model-catalog", ago(9, 14, 20), 6, "Đặt tên cho trường effort trong AgentSession", [
    ["user", "Theo từ điển thì gọi là gì?"],
    ["agent", "docs/product/dictionary.md dùng effort. Giữ nguyên tên đó."],
  ]),
  transcript("01990c1d", "codex", FLOW, "main", ago(23, 11, 2), 31, "Dựng khung CI cho Ubuntu và macOS", [
    ["user", "Ubuntu có cần chạy job desk không?"],
    ["agent", "Không. Ubuntu chạy fmt, clippy và test cho flow-local; macOS chạy đủ."],
  ]),
  transcript("e3b5f7c1", "claude", "/preview/other", null, ago(0, 0, 35), 16, "Tổng hợp dữ liệu xe thành báo cáo HTML", [
    ["user", "Biểu đồ cần chia theo tháng."],
    ["agent", "Đã sửa report/charts.js, dữ liệu lấy từ data/vehicles.csv."],
  ]),
  transcript("01996dd2", "codex", "/preview/other", null, ago(1, 16, 45), 9, "Đọc tệp CSV có mã hoá lạ", [
    ["user", "Cột tên bị lỗi dấu."],
    ["agent", "Tệp dùng Windows-1258. scripts/import.py đã đổi sang UTF-8 khi đọc."],
  ]),
  transcript("b81e4406", "claude", "/preview/other/api", "main", ago(5, 8, 30), 21, "Thêm phân trang cho danh sách xe", [
    ["user", "Dùng con trỏ, không dùng số trang."],
    ["agent", "Đã đổi sang next_cursor trong api/README.md."],
  ]),
];

const SKIPPED: SkippedTranscript[] = [
  { path: "~/.claude/projects/-preview-flow/d90b1f77.jsonl", reason: "damaged", detail: "invalid JSON at line 412" },
  { path: "~/.codex/sessions/2026/12/03/rollout-0198ff21.jsonl", reason: "damaged", detail: "missing session_meta" },
  { path: "~/.claude/projects/-preview-flow/4c02ee9a.jsonl", reason: "too_large", detail: "731 MB, limit 512 MB" },
];

export function excerptOf(texts: string[], query: string): string | undefined {
  const wanted = fold(query.trim());
  for (const text of texts) {
    const plain = text.normalize("NFC").replace(/\s+/g, " ").trim();
    const at = fold(plain).indexOf(wanted);
    if (at < 0) continue;
    const start = Math.max(0, at - 24);
    const end = Math.min(plain.length, start + EXCERPT);
    return `${start > 0 ? "…" : ""}${plain.slice(start, end)}${end < plain.length ? "…" : ""}`;
  }
  return undefined;
}

const success = <T>(data: T): Success<T> => ({ data, meta: { request_id: crypto.randomUUID(), generated_at: new Date().toISOString(), duration_ms: 12 }, warnings: [] });
const desk = async <T>(command: string, input?: object) => (await window.__TAURI__!.core.invoke(command, input)) as T;
const pathOf = ({ agent, folder, id }: Transcript) => (agent === "claude" ? `${SOURCES.claude}/${folder.replaceAll("/", "-")}/${id}.jsonl` : `${SOURCES.codex}/2026/12/rollout-${id}.jsonl`);

const shownOf = ({ lines: _lines, redacted: _redacted, ...session }: Transcript, excerpt: string | null = null): PastSession => ({ ...session, worktree: session.folder_exists ? session.folder : null, excerpt });

function find(id: unknown): Transcript {
  const found = TRANSCRIPTS.find((item) => item.id === id);
  if (!found) throw { error: { code: "invalid_argument", message: `no transcript with id ${String(id)}`, hint: null, causes: [] }, meta: { request_id: crypto.randomUUID() } };
  return found;
}

export const handlers: Record<string, Handler> = {
  list_past_sessions: ({ query }): Success<PastSessionList> => {
    const here = TRANSCRIPTS.filter(({ folder }) => FLOW_FOLDERS.includes(folder));
    const text = String(query).trim();
    const sessions = here.flatMap((item) => {
      if (text === "") return [shownOf(item)];
      const inside = excerptOf(item.lines.map(([, line]) => line), text);
      const isNamed = excerptOf([item.title, item.folder, item.branch ?? "", item.agent], text) !== undefined;
      return inside !== undefined || isNamed ? [shownOf(item, inside ?? null)] : [];
    });
    const sources = (Object.keys(SOURCES) as (keyof typeof SOURCES)[]).map((agent) => ({
      agent,
      path: SOURCES[agent],
      files: TRANSCRIPTS.filter((item) => item.agent === agent).length + SKIPPED.filter(({ path }) => path.startsWith(SOURCES[agent])).length,
    }));
    return success({ sessions, total: here.length, capped: 0, partly_searched: 0, elsewhere: TRANSCRIPTS.length - here.length, subagents: 14, empty: 1, sources, skipped: SKIPPED });
  },
  read_past_session: ({ id, before }): Success<PastSessionPage> => {
    const found = find(id);
    const total = found.lines.length;
    const end = before === null ? total : Number(before);
    const start = Math.max(0, end - SHOWN_TURNS);
    const turns = found.lines.slice(start, end).map(([speaker, text], index) => ({ speaker, text, at: found.last_active_at - (total - 1 - start - index) * 95_000, omitted_characters: 0 }));
    return success({ session: shownOf(found), path: pathOf(found), turns, earlier_turns: start, redacted_lines: found.redacted, hidden_items: found.turns * 4, unread_lines: 0 });
  },
  resume_past_session: async ({ id }): Promise<AgentSession> => {
    const found = find(id);
    const started = await desk<AgentSession>("create_agent_session", { worktree: found.folder, agent: found.agent, place: { kind: "here" } });
    return Object.assign(started, { resumed_from: found.id, resumed_title: found.title });
  },
};
