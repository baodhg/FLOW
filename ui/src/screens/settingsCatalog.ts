import { fold } from "../kit";

export type SettingValue = string | number | boolean;
export type SettingId = keyof typeof SETTINGS;
export type Overrides = Record<string, unknown>;

interface Base {
  label: string;
  detail: string;
  keywords?: string;
}
interface Choice extends Base {
  kind: "choice";
  initial: string;
  options: { value: string; label: string }[];
}
interface Toggle extends Base {
  kind: "toggle";
  initial: boolean;
}
interface Amount extends Base {
  kind: "amount";
  initial: number;
  min: number;
  max: number;
  step: number;
  unit: string;
}
interface Text extends Base {
  kind: "text";
  initial: string;
  placeholder: string;
  check: (value: string) => string | undefined;
}
export type Setting = Choice | Toggle | Amount | Text;

const LOOPBACK = /^(127(?:\.\d{1,3}){3}|\[::1\]):(\d{1,5})$/;

export function checkEndpoint(value: string): string | undefined {
  const parts = LOOPBACK.exec(value);
  if (!parts) {
    return /^[\d.]+:\d+$/.test(value)
      ? "Địa chỉ này nằm ngoài máy. Model chỉ chạy trên máy này, dùng địa chỉ bắt đầu bằng 127."
      : "Cần địa chỉ IP và cổng, ví dụ 127.0.0.1:8080.";
  }
  const host = parts[1]!;
  if (host !== "[::1]" && host.split(".").some((part) => Number(part) > 255 || String(Number(part)) !== part)) return "Địa chỉ IP chưa đúng: mỗi phần là số từ 0 đến 255.";
  const port = Number(parts[2]);
  return port >= 1 && port <= 65535 ? undefined : "Cổng phải từ 1 đến 65535.";
}

const checkProgram = (value: string) => (value === "" || value.startsWith("/") ? undefined : "Cần đường dẫn đầy đủ, bắt đầu bằng dấu /. Để trống thì FLOW tự tìm.");

const define = <T extends Record<string, Setting>>(settings: T) => settings;

export const SETTINGS = define({
  "appearance.theme": {
    kind: "choice",
    label: "Nền",
    detail: "Theo máy thì đổi cùng lúc với hệ điều hành.",
    keywords: "theme dark light sáng tối giao diện màu",
    initial: "system",
    options: [
      { value: "system", label: "Theo máy" },
      { value: "light", label: "Sáng" },
      { value: "dark", label: "Tối" },
    ],
  },
  "appearance.motion": {
    kind: "choice",
    label: "Chuyển động",
    detail: "Giảm thì bảng mở ngay và vòng xoay đứng yên.",
    keywords: "motion animation hiệu ứng",
    initial: "system",
    options: [
      { value: "system", label: "Theo máy" },
      { value: "reduce", label: "Giảm" },
    ],
  },
  "appearance.code_size": {
    kind: "amount",
    label: "Cỡ chữ mã",
    detail: "Áp dụng cho đoạn mã và diff.",
    keywords: "font size cỡ chữ code",
    initial: 13,
    min: 11,
    max: 20,
    step: 1,
    unit: "px",
  },
  "appearance.code_wrap": {
    kind: "toggle",
    label: "Xuống dòng khi mã dài",
    detail: "Tắt thì cuộn ngang để đọc hết dòng.",
    keywords: "wrap word cuộn ngang",
    initial: false,
  },
  "layout.status_harness": {
    kind: "toggle",
    label: "Harness ở thanh trạng thái",
    detail: "Model, phần bỏ qua và mức chia sẻ thì luôn hiện.",
    keywords: "status bar đáy phiên bản",
    initial: true,
  },
  "layout.status_machine": {
    kind: "toggle",
    label: "Máy ở thanh trạng thái",
    detail: "Hiện swap đang dùng, bấm vào để xem chip và bộ nhớ.",
    keywords: "status bar đáy swap ram",
    initial: true,
  },
  "search.match_case": {
    kind: "toggle",
    label: "Phân biệt hoa thường",
    detail: "Bật thì tìm Token sẽ bỏ qua token và TOKEN.",
    keywords: "case Aa",
    initial: false,
  },
  "search.whole_word": {
    kind: "toggle",
    label: "Khớp nguyên từ",
    detail: "Bật thì tìm token sẽ bỏ qua tokenize.",
    keywords: "whole word",
    initial: false,
  },
  "search.regex": {
    kind: "toggle",
    label: "Biểu thức chính quy",
    detail: "Bật thì từ gõ vào là mẫu, ví dụ redact(ed)? khớp cả hai dạng.",
    keywords: "regex regexp",
    initial: false,
  },
  "context.budget_tokens": {
    kind: "amount",
    label: "Ngân sách ngữ cảnh",
    detail: "Càng lớn càng phải chờ lâu ở lượt đầu. Đo trên Apple M6 32 GB: prompt 8K chờ 12,3 giây, prompt 16K chờ 23,4 giây.",
    keywords: "budget token context",
    initial: 8000,
    min: 2000,
    max: 28000,
    step: 1000,
    unit: "token",
  },
  "context.chunk_limit": {
    kind: "amount",
    label: "Số đoạn mã tối đa",
    detail: "Đoạn không vừa ngân sách vẫn được nêu tên ở dải ngữ cảnh.",
    keywords: "limit chunk đoạn",
    initial: 12,
    min: 1,
    max: 40,
    step: 1,
    unit: "đoạn",
  },
  "model.endpoint": {
    kind: "text",
    label: "Địa chỉ máy chủ model",
    detail: "Chỉ nhận địa chỉ trên máy này.",
    keywords: "llama-server endpoint loopback port cổng",
    initial: "127.0.0.1:8080",
    placeholder: "127.0.0.1:8080",
    check: checkEndpoint,
  },
  "harness.enabled": {
    kind: "toggle",
    label: "Dùng luật và ghi nhớ của Harness",
    detail: "Tắt thì FLOW vẫn chạy, chỉ thiếu luật dự án trong ngữ cảnh.",
    keywords: "rule memory plan luật kế hoạch",
    initial: true,
  },
  "harness.program": {
    kind: "text",
    label: "Chương trình Harness",
    detail: "Để trống thì tìm lệnh flow đã cài.",
    keywords: "path executable đường dẫn",
    initial: "",
    placeholder: "Tự tìm",
    check: checkProgram,
  },
});

export type ModuleId = "updates" | "appearance" | "layout" | "shortcuts" | "search" | "context" | "model" | "harness" | "agent" | "worktree" | "mcp" | "sharing" | "safety" | "data";

export interface Module {
  id: ModuleId;
  title: string;
  detail: string;
  group: string;
  keywords: string;
  settings: SettingId[];
}

const under = (prefix: string) => (Object.keys(SETTINGS) as SettingId[]).filter((id) => id.startsWith(`${prefix}.`));

export const MODULES: Module[] = [
  { id: "appearance", title: "Giao diện", detail: "Nền, chuyển động và chữ mã.", group: "Cá nhân", keywords: "", settings: under("appearance") },
  { id: "layout", title: "Bố cục", detail: "Cách sắp các vùng trong workspace.", group: "Cá nhân", keywords: "độ rộng cột thanh bên", settings: under("layout") },
  { id: "shortcuts", title: "Phím tắt", detail: "Các phím đang dùng được.", group: "Cá nhân", keywords: "keyboard bàn phím shortcut", settings: [] },
  { id: "search", title: "Tìm mã", detail: "Ba lựa chọn này được áp sẵn mỗi khi mở ô tìm mã.", group: "Chức năng", keywords: "", settings: under("search") },
  { id: "context", title: "Ngữ cảnh", detail: "Lượng mã và luật đưa cho model mỗi lần hỏi.", group: "Chức năng", keywords: "hỏi đáp ask", settings: under("context") },
  { id: "model", title: "Model", detail: "Máy chủ model chạy trên máy này.", group: "Kết nối", keywords: "", settings: under("model") },
  { id: "harness", title: "FLOW Harness", detail: "Nguồn luật, kế hoạch và ghi nhớ của dự án.", group: "Kết nối", keywords: "", settings: under("harness") },
  { id: "agent", title: "Agent", detail: "Chương trình chạy trong phiên agent.", group: "Kết nối", keywords: "claude codex", settings: [] },
  { id: "worktree", title: "Worktree", detail: "Lệnh chạy khi tạo hoặc xoá worktree agent.", group: "Kết nối", keywords: "setup archive chép dùng chung", settings: [] },
  { id: "mcp", title: "MCP", detail: "Server dùng chung cho mọi agent trên máy.", group: "Kết nối", keywords: "server công cụ tool claude codex url npx", settings: [] },
  { id: "sharing", title: "Chia sẻ qua MCP", detail: "Agent khác được đọc gì ở từng repo.", group: "Kết nối", keywords: "agent quyền local only tiêu chuẩn mở rộng repo", settings: [] },
  { id: "updates", title: "Cập nhật", detail: "Chỉ báo bản mới trong Hộp tin. Không tự tải hay cài.", group: "Hệ thống", keywords: "version release update phiên bản", settings: [] },
  { id: "safety", title: "An toàn", detail: "Các lớp bảo vệ luôn bật, không có nút tắt.", group: "Hệ thống", keywords: "bí mật secret loopback che", settings: [] },
  { id: "data", title: "Dữ liệu cài đặt", detail: "Những gì đang khác mặc định.", group: "Hệ thống", keywords: "json đặt lại reset mặc định chép", settings: [] },
];

export const SHORTCUTS = [
  { label: "Đi tới tab, worktree, repo, tệp", keys: ["⌘P"] },
  { label: "Tìm chức năng", keys: ["⌘K"] },
  { label: "Mở Cài đặt", keys: ["⌘,"] },
  { label: "Gập hoặc mở thanh bên", keys: ["⌘B"] },
  { label: "Chỗ khớp hoặc thay đổi sau", keys: ["⌘G", "F4"] },
  { label: "Chỗ khớp hoặc thay đổi trước", keys: ["⇧⌘G", "⇧F4"] },
  { label: "Đổi độ rộng khi đang chọn vạch", keys: ["←", "→"] },
  { label: "Workspace, Tổng quan", keys: ["⌘1", "⌘2"] },
  { label: "Mở thư mục", keys: ["⌘O"] },
  { label: "Phiên agent mới", keys: ["⌘N"] },
  { label: "Tệp, Tìm mã, Thay đổi, Nhận xét", keys: ["⇧⌘E", "⇧⌘F", "⇧⌘R", "⇧⌘M"] },
  { label: "Hỏi mã", keys: ["⌃⌘I"] },
  { label: "Gập hoặc mở khung bên phải", keys: ["⌥⌘B"] },
  { label: "Hiện hoặc gập khung dưới", keys: ["⌃`"] },
  { label: "Terminal mới", keys: ["⌃⇧`"] },
  { label: "Chia nhóm tab sang phải, xuống dưới", keys: ["⌘\\", "⇧⌘\\"] },
  { label: "Đóng tab", keys: ["⌘W"] },
];

export const SAFEGUARDS = [
  { label: "Model chỉ chạy trên máy này", detail: "Địa chỉ ngoài máy bị từ chối, không qua proxy, không theo chuyển hướng." },
  { label: "Bỏ qua tệp nhạy cảm", detail: "Tệp khoá và tệp môi trường không được đọc, số tệp bỏ qua luôn hiện." },
  { label: "Che dòng giống bí mật", detail: "Nhận theo mẫu nên có thể sót. Số dòng bị che luôn hiện." },
  { label: "Không đi theo liên kết ra ngoài repo", detail: "Liên kết tượng trưng không được đọc." },
];

export const LEVELS = [
  { value: "local_only", label: "Chỉ máy này" },
  { value: "standard", label: "Tiêu chuẩn" },
  { value: "extended", label: "Mở rộng" },
] as const;
export type Level = (typeof LEVELS)[number]["value"];

export const SHARED_DATA = [
  { label: "Đoạn mã và luật dự án", from: 1 },
  { label: "Ghi nhớ cá nhân và kế hoạch nội bộ", from: 2 },
  { label: "Thông tin chi tiết về máy", from: 3 },
  { label: "Bí mật đã nhận diện", from: 3 },
];

export const isLevel = (value: unknown): value is Level => LEVELS.some((level) => level.value === value);
export const sharingKey = (repo: string) => `sharing.${repo}`;

export function isUsable(id: string, value: unknown): value is SettingValue {
  if (id.startsWith("sharing.")) return isLevel(value) && value !== "local_only";
  const setting = Object.hasOwn(SETTINGS, id) ? (SETTINGS[id as SettingId] as Setting) : undefined;
  if (!setting) return false;
  if (setting.kind === "toggle") return typeof value === "boolean";
  if (setting.kind === "choice") return setting.options.some((option) => option.value === value);
  if (setting.kind === "text") return typeof value === "string" && setting.check(value) === undefined;
  return typeof value === "number" && Number.isInteger(value) && value >= setting.min && value <= setting.max;
}

export function valueOf(overrides: Overrides, id: SettingId): SettingValue {
  const value = overrides[id];
  return isUsable(id, value) ? value : SETTINGS[id].initial;
}

export function withValue(overrides: Overrides, id: string, value: SettingValue): Overrides {
  const { [id]: _previous, ...rest } = overrides;
  const initial = id.startsWith("sharing.") ? "local_only" : SETTINGS[id as SettingId].initial;
  return value === initial ? rest : { ...rest, [id]: value };
}

export const isOverrides = (value: unknown): value is Overrides => typeof value === "object" && value !== null && !Array.isArray(value);

export function matchesWords(query: string, ...texts: (string | undefined)[]): boolean {
  const haystack = fold(texts.filter(Boolean).join(" "));
  return fold(query).split(/\s+/).filter(Boolean).every((word) => haystack.includes(word));
}
