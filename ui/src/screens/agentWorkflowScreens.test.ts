import assert from "node:assert/strict";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { buildSync } from "esbuild";
import { brandOf } from "../kit/brands.ts";

type Props = Record<string, unknown>;
type Component = (props: Props) => { props: Props };
interface Screens {
  setLanguage: (language: "en" | "vi") => void;
  createElement: (component: Component, props: Props) => unknown;
  renderToStaticMarkup: (element: unknown) => string;
  ActivityList: Component;
  AgentRequest: Component;
  FailureNotice: Component;
  LaunchNotice: Component;
  HandoffRelay: Component;
  ReviewMark: Component;
  SessionChanges: Component;
  SidebarLists: Component;
  StaleContexts: Component;
  WorktreeTree: Component;
}

const { outputFiles } = buildSync({
  stdin: {
    contents: `
  export { setLanguage } from "../language";
  export { createElement } from "react";
  export { renderToStaticMarkup } from "react-dom/server.edge";
  export { ActivityList, SidebarLists } from "./ActivityList";
  export { AgentRequest } from "./AgentRequest";
  export { FailureNotice, LaunchNotice } from "./FailureNotice";
  export { HandoffRelay } from "./HandoffRelay";
  export { ReviewMark } from "./AgentParts";
  export { SessionChanges } from "./SessionChanges";
  export { StaleContexts } from "./StaleContexts";
  export { WorktreeTree } from "./WorktreeTree";
`,
    resolveDir: fileURLToPath(new URL(".", import.meta.url)),
  },
  bundle: true,
  write: false,
  format: "esm",
  jsx: "automatic",
  loader: { ".css": "empty" },
  define: { "process.env.NODE_ENV": '"production"' },
});
const screens = (await import(`data:text/javascript;base64,${Buffer.from(outputFiles[0]!.contents).toString("base64")}`)) as Screens;
screens.setLanguage("vi");
const draw = (component: Component, props: Props) => screens.renderToStaticMarkup(screens.createElement(component, props));
const nothing = () => undefined;

const TREE = "/repo/trees/fix-login";
const session = (id: number, name: string, state: string, family: string | null = name, provider = "Anthropic") => ({ id, name, provider, family, branch: "feat/fix-login", worktree: TREE, owns_worktree: true, state, exit_code: null, running_seconds: 2, started_at: 1, error: null, has_started: true, setup: null, archive: null, agent_session_id: null, resumed_from: null, resumed_title: null, source: "hook", source_reason: null, question: null });
const tree = { kind: "git", id: "tree-1", path: TREE, repository: "flow", base_branch: "main", branch: "feat/fix-login", changed: 1, untracked: 0, upstream: null, is_upstream_gone: false, ahead: 0, behind: 0 };
const list = { data: { worktrees: [tree], unreadable: [], skipped: 0 }, failure: undefined, isBusy: false, reload: nothing };
const sidebar = (sessions: unknown[], reviews: unknown[]) => ({ list, failure: undefined, sessions, branches: [], reviews, selected: undefined, shownSession: undefined, onWorktree: nothing, onSession: nothing, onNewAgent: nothing, onTreeMenu: nothing, onSessionMenu: nothing, onReview: nothing, onChange: nothing, root: "/repo", shownPast: undefined, onPast: nothing });
const marks = (markup: string) => markup.match(/<button[^>]*aw-review-mark[^>]*>/g) ?? [];

const done = session(3, "claude", "done");
const running = session(4, "codex", "running", "codex", "OpenAI");
const reviews = [{ session: done, reason: "Chưa ghi nhận kiểm tra\nChưa duyệt diff" }];

test("cây và danh sách Agent đặt một ký hiệu diff ở đúng phiên cần review, lý do nằm trong tooltip", () => {
  for (const component of [screens.WorktreeTree, screens.ActivityList]) {
    const markup = draw(component, sidebar([done, running], reviews));
    assert.equal(marks(markup).length, 1);
    assert.match(marks(markup)[0]!, /aria-label="Cần review thay đổi"/);
    assert.match(marks(markup)[0]!, /data-tip="Cần review thay đổi\nChưa ghi nhận kiểm tra\nChưa duyệt diff"/);
    assert.equal(marks(draw(component, sidebar([done, running], []))).length, 0);
  }
});

test("bấm ký hiệu cần review thì mở diff", () => {
  let opened = 0;
  const mark = screens.ReviewMark({ reason: "Chưa duyệt diff", onOpen: () => opened++ });
  (mark.props.onClick as () => void)();
  assert.equal(opened, 1);
});

test("tab Agent có chấm báo khi chỉ còn cây cần review, và thanh bên không còn ô Cần xử lý", () => {
  assert.match(draw(screens.SidebarLists, sidebar([done], reviews)), /data-wanted/);
  const quiet = draw(screens.SidebarLists, sidebar([done], []));
  assert.doesNotMatch(quiet, /data-wanted/);
  assert.doesNotMatch(quiet, /Cần xử lý/);
});

const request = (sessions: unknown[], attachments: unknown[] = [], instruction = "sửa lỗi") => draw(screens.AgentRequest, { request: { worktree: TREE, instruction, attachments }, tree, sessions, onSend: nothing, onClose: nothing });
const radios = (markup: string) => markup.match(/<button[^>]*role="radio".*?<\/button>/gs) ?? [];
const sendButton = (markup: string) => /<button[^>]*fl-button-primary[^>]*>/.exec(markup)?.[0];

test("xem yêu cầu dưới dạng tài liệu Markdown và có nút xem nguyên văn", () => {
  const markup = request([], [], "# Sửa lỗi\n\n- **Kiểm tra** `login`\n- Chạy test");
  assert.match(markup, /aria-pressed="true">Markdown</);
  assert.match(markup, /aria-pressed="false">Nguyên văn</);
  assert.match(markup, /<h1>Sửa lỗi<\/h1>.*<ul>.*<strong>Kiểm tra<\/strong> <code>login<\/code>/s);
});

test("terminal thường: nút Dán vào phiên giải thích trong tooltip, hộp không có câu văn; cầu nối thì nút gửi", () => {
  const advice = /Kiểm tra nội dung và tự nhấn Enter trong terminal/;
  const markup = request([running]);
  assert.match(sendButton(markup)!, advice);
  assert.match(markup, /Dán vào phiên</);
  assert.doesNotMatch(markup.replaceAll(/<[^>]*>/g, ""), advice);
  const bridge = request([{ ...running, codex_stdio: true }]);
  assert.match(bridge, /Gửi yêu cầu</);
  assert.doesNotMatch(bridge, advice);
});

test("tài liệu giữ riêng nguồn và số dòng bị loại khi nhiệm vụ có khối mã chưa đóng", () => {
  const markup = request([], [{ worktree: TREE, label: "**a**.md", first: 8, lines: ["# Tệp", "[redacted]", "```", "<img src=x>"] }], "Kiểm tra\n\n```ts\nconst a = 1");
  assert.match(markup, /<pre><code>const a = 1<\/code><\/pre>/);
  assert.match(markup, /Source: \/repo\/trees\/fix-login \/ \*\*a\*\*\.md:8-11/);
  assert.match(markup, /<pre><code>8: # Tệp\n10: ```\n11: &lt;img src=x&gt;<\/code><\/pre>/);
  assert.match(markup, /1 redacted lines excluded; 0 omitted lines/);
  assert.doesNotMatch(markup, /<img|<h1>|\[redacted\]/);
});

test("liên kết, hình và HTML trong nhiệm vụ chỉ hiện chữ, không tạo tài nguyên", () => {
  const markup = request([], [], "[Xem](https://example.org) ![Ảnh](https://example.org/a) <img src=x>");
  const doc = markup.split('class="aw-document"')[1]!;
  assert.match(doc, /https:\/\/example.org\/a/);
  assert.match(doc, /&lt;img src=x&gt;/);
  assert.doesNotMatch(doc, /<(a |img|iframe|script|link )/);
});

test("Markdown giữ nhãn khối mã và phần thừa ở dòng bảng có lệnh dùng ống dẫn", () => {
  const markup = request([], [], "```sh Kiểm thử\necho a\n```\n\nTệp | Lệnh\n--- | ---\nLog | cat abc | grep lỗi");
  const doc = markup.split('class="aw-document"')[1]!;
  assert.match(doc, /sh Kiểm thử/);
  assert.match(doc, /cat abc \| grep lỗi/);
  assert.match(request([], [], "|A|B|\n|---|---|\n|1|2|"), /<table>.*<td>2<\/td>/s);
});

test("dấu ống dẫn đã thoát nằm trong ô, kể cả ở cuối bảng Markdown", () => {
  const markup = request([], [], "Tệp | Lệnh\n--- | ---\nLog | cat abc \\| grep lỗi\nMẫu | a \\|");
  assert.match(markup, /<table>.*<td>cat abc \| grep lỗi<\/td>.*<td>a \|<\/td>/s);
});

test("chỉ có một agent nhận được thì chọn sẵn và gửi được", () => {
  const markup = request([done, session(9, "codex", "exited", "codex", "OpenAI")]);
  assert.equal(radios(markup).length, 1);
  assert.match(radios(markup)[0]!, /aria-checked="true"/);
  assert.doesNotMatch(sendButton(markup)!, /disabled/);
});

test("nhiều agent thì mỗi nút có logo, tên, ký hiệu nơi chạy và chưa nút nào được chọn", () => {
  const markup = request([done, running]);
  const [claude, codex] = radios(markup);
  assert.equal(radios(markup).length, 2);
  assert.doesNotMatch(markup, /aria-checked="true"|<select/);
  assert.ok(claude!.includes(brandOf("claude")!.path) && claude!.includes("claude"));
  assert.ok(codex!.includes(brandOf("codex")!.path));
  assert.match(codex!, /class="ag-provider"[^>]*aria-label="Gửi mã tới OpenAI"/);
  assert.match(sendButton(markup)!, /disabled/);
});

test("hai phiên trùng tên phân biệt được bằng mã phiên", () => {
  const [first, second] = radios(request([done, session(8, "claude", "running")]));
  assert.match(first!, /#3/);
  assert.match(second!, /#8/);
});

test("không có agent nào thì còn trạng thái ngắn và nút chép, không có nút gửi", () => {
  const markup = request([session(9, "codex", "exited")]);
  assert.match(markup, /role="status"[^>]*>Chưa có agent đang chạy</);
  assert.match(markup, /Chép yêu cầu/);
  assert.equal(sendButton(markup), undefined);
});

test("ngữ cảnh là chip có phạm vi dòng và nút bỏ, bản xem trước vẫn đủ nội dung", () => {
  const markup = request([done], [{ worktree: TREE, label: "src/a.ts", first: 10, lines: ["one", "two"] }]);
  assert.match(markup, /src\/a\.ts:10-11/);
  assert.match(markup, /aria-label="Bỏ src\/a\.ts:10-11"/);
  assert.match(markup, /10: one\n11: two/);
});

test("vượt 65.536 ký tự thì số đếm báo lỗi và không gửi được", () => {
  const over = request([done], [], "a".repeat(65_537));
  assert.match(over, /data-over="true"[^>]*>65\.537\/65\.536</);
  assert.match(sendButton(over)!, /disabled/);
  assert.doesNotMatch(request([done]), /data-over/);
});

test("worktree hiện bằng tên nhánh, đường dẫn đầy đủ nằm trong tooltip", () => {
  assert.match(request([done]), new RegExp(`data-tip="${TREE}"[^>]*>.*?feat/fix-login`));
});

const handoff = (sessions: unknown[], status?: unknown, state = "clean") => draw(screens.AgentRequest, {
  request: {
    worktree: TREE,
    instruction: "kiểm tra đăng nhập",
    handoff: {
      origin: running, omissions: ["2 bản ghi chẩn đoán"],
      snapshot: { target: TREE, document: {
        source: { branch: tree.branch, commit: "b".repeat(40), state },
        verification: [{ check: "cargo test", result: "passed", reference: "commit:" + "a".repeat(40) }],
      } },
    },
    attachments: [{ label: "Tên tệp", worktree: TREE, first: 1, lines: ["login.ts", "login.test.ts"] }],
  },
  tree, sessions, status, onSend: nothing, onClose: nothing,
});

test("đối chiếu từng kiểm tra với HEAD đã ghi nhận mà không đổi bản gửi", () => {
  const at = (id: string) => handoff([done], { worktree: TREE, current: { branch: tree.branch, head: id.repeat(40) }, changed_files: 0 });
  const first = at("a");
  const moved = at("b");
  assert.match(first, /Khác commit.*cargo test.*Cùng commit/s);
  assert.match(moved, /Cùng commit.*cargo test.*Khác commit/s);
  assert.match(handoff([]), /Chưa đối chiếu/);
  const preview = (markup: string) => /class="aw-preview"[^>]*>(.*?)<\/textarea>/s.exec(markup)![1]!;
  assert.equal(preview(first), preview(moved));
  assert.doesNotMatch(preview(first), /commit|HEAD|đối chiếu/);
  assert.doesNotMatch(request([done]), /Chưa đối chiếu/);
});

test("nêu riêng thay đổi chưa commit ở nguồn và worktree kể cả khi trùng HEAD", () => {
  const observed = { worktree: TREE, current: { branch: tree.branch, head: "b".repeat(40) }, changed_files: 1 };
  const dirty = handoff([done], observed, "dirty");
  assert.match(dirty, /Cùng commit.*Nguồn có thay đổi chưa commit.*Worktree có thay đổi chưa commit/s);
  const unknown = handoff([done], { ...observed, changed_files: 0 }, "unknown");
  assert.match(unknown, /Chưa rõ trạng thái nguồn/);
  assert.doesNotMatch(unknown, /có thay đổi chưa commit/);
});

test("bàn giao luôn đợi người dùng chọn kể cả khi chỉ có một phiên nhận", () => {
  for (const available of [[done], [done, session(8, "codex", "running", "codex", "OpenAI")]]) {
    const markup = handoff(available);
    assert.match(markup, /Đang giữ việc.*OpenAI.*#4.*Nơi nhận.*Anthropic.*#3/s);
    assert.equal(radios(markup).length, available.length);
    assert.doesNotMatch(markup, /aria-checked="true"|·/);
    assert.match(sendButton(markup)!, /disabled/);
  }
});

test("phần không gửi nêu các mục loại ra và không lẫn vào bản xem trước", () => {
  const markup = handoff([done]);
  assert.match(markup, /Không gửi.*lịch sử chat.*diff.*nội dung tệp.*quyền agent.*2 bản ghi chẩn đoán/s);
  const preview = /class="aw-preview"[^>]*>(.*?)<\/textarea>/s.exec(markup)![1]!;
  assert.match(preview, /login\.test\.ts/);
  assert.doesNotMatch(preview, /bản ghi chẩn đoán/);
});

test("bàn giao không có nơi nhận vẫn giữ thông tin loại trừ", () => {
  const markup = handoff([]);
  assert.match(markup, /Chưa có phiên nhận phù hợp/);
  assert.match(markup, /Không gửi/);
  assert.equal(sendButton(markup), undefined);
});

test("thẻ phiên đã đóng vẫn có tên và số phiên, không chọn thay nơi nhận", () => {
  const markup = draw(screens.HandoffRelay, {
    origin: running, options: [session(8, "claude", "running")], unavailable: { agent: done, reason: "đã đóng" },
    locked: false, transferring: false, onSelect: nothing, onFinish: nothing,
  });
  assert.match(markup, /role="status".*claude #3.*đã đóng/s);
  assert.doesNotMatch(markup, /aria-checked="true"|Đã gửi/);
  assert.equal(radios(markup).length, 1);
});

test("yêu cầu bị từ chối thì nêu ngay nguyên nhân của lõi", () => {
  const message = "invalid regular expression at position 3: unclosed group";
  const markup = draw(screens.FailureNotice, { title: "Chưa tìm được", failure: { error: { code: "invalid_argument", message, hint: null, causes: [] }, meta: { request_id: "1" } } });
  const beforeDetails = markup.split("<details")[0]!;
  assert.ok(beforeDetails.includes(message));
});

test("Escape ở cảnh báo mở phiên chỉ lùi một bước và không đóng hộp tạo phiên", () => {
  let dismissed = 0;
  let stopped = 0;
  let prevented = 0;
  const notice = {
    issue: { failure: { error: { code: "model_loading", message: "Loading", causes: [] }, meta: {} }, failedAt: 0 },
    action: "Tạo phiên", detail: "Thử lại", disabled: false, retry: nothing, settings: nothing,
    dismiss: () => dismissed++,
  };
  let keyDown: (event: Props) => void = () => assert.fail("Thiếu xử lý bàn phím");
  draw(() => {
    const element = screens.LaunchNotice(notice);
    keyDown = element.props.onKeyDown as (event: Props) => void;
    return element;
  }, {});
  const press = (key: string) => keyDown({ key, stopPropagation: () => stopped++, preventDefault: () => prevented++ });
  press("Tab");
  assert.deepEqual([dismissed, stopped, prevented], [0, 0, 0]);
  press("Escape");
  assert.deepEqual([dismissed, stopped, prevented], [1, 1, 1]);
});

test("lỗi tải danh sách có nút đọc lại kèm lý do cho thanh bên thu gọn ở cả hai cách xếp", () => {
  const failure = { error: { code: "invalid_argument", message: "Folder unavailable", causes: [] }, meta: { request_id: "1" } };
  for (const component of [screens.WorktreeTree, screens.ActivityList]) {
    const markup = draw(component, { ...sidebar([], []), list: { ...list, data: undefined, failure } });
    assert.match(markup, /aria-label="Đọc lại danh sách worktree[^"]*Folder unavailable"/);
    assert.match(markup, /Chưa liệt kê được worktree/);
  }
});

test("nêu lỗi Git đúng cây khi chưa đối chiếu và giữ nguyên văn bản gửi", () => {
  const problem = { code: "workspace_unreadable", message: "cannot list the changed files", causes: ["git status output exceeded the size limit"], hint: null };
  const preview = (markup: string) => /class="aw-preview"[^>]*>(.*?)<\/textarea>/s.exec(markup)![1]!;
  for (const issue of [{ error: problem, current: null }, { files_error: problem, current: { branch: tree.branch, head: "a".repeat(40) } }]) {
    const markup = handoff([done], { worktree: TREE, ...issue });
    assert.match(markup, /role="alert"[^>]*>cannot list the changed files: git status output exceeded the size limit/);
    assert.match(markup, /Chưa đối chiếu/);
    assert.doesNotMatch(markup, /Cùng commit|Khác commit/);
    assert.equal(preview(markup), preview(handoff([done])));
    assert.doesNotMatch(handoff([done], { worktree: "/other", ...issue }), /cannot list the changed files|git status output/);
  }
});

const sectionOf = (markup: string, label: string) => markup.match(new RegExp(`<section class="ws-branch"[^>]* aria-label="${label}">(.*?)</section>`))?.[1];
const changesOf = (peers: Props[], isTracked: boolean) => {
  const source = { id: 3, name: peers[0]!.name, branch: "feat/fix-login", path: TREE, worktree: "tree-1", isTracked, peers };
  const branch = { worktree: TREE, files: [{ path: "src/app.ts", status: "modified", sessions: [3], reason: null }], files_error: null, error: null, files_omitted: 0 };
  return draw(screens.SessionChanges, { branches: [branch], active: source, others: [], included: [], toggle: nothing, onSession: nothing, onGit: nothing, view: { seen: {} }, children: null });
};

test("Theo phiên xếp tệp bên trong nhánh của nó, hàng nhánh thu mở được và nêu tên đầy đủ", () => {
  const inside = sectionOf(changesOf([{ id: 3, name: "claude", family: "claude" }], true), "Nhánh feat/fix-login");
  assert.match(inside!, /^<button[^>]*aria-expanded="true"[^>]*>.*aria-label="Nhánh đang đứng".*<strong[^>]*>feat\/fix-login<\/strong>.*1 tệp.*<\/button><div class="rv-files"><ul><li[^>]*>.*app\.ts/);
});

test("agent không báo lần sửa thì tệp đoán nằm nhóm riêng, không tính là phần của agent", () => {
  const markup = changesOf([{ id: 3, name: "agy", family: "antigravity" }], false);
  assert.doesNotMatch(sectionOf(markup, "Nhánh feat/fix-login")!, /app\.ts|1 tệp/);
  assert.match(sectionOf(markup, "Theo giờ sửa")!, /1 tệp.*app\.ts/);
  assert.match(markup, /class="ws-tracking".*agy không báo lần sửa tệp/);
  assert.doesNotMatch(markup, /Cài hook/);
});

test("đoạn đã đổi hiện cả hai bản để chọn; dòng đã mất hoặc tệp không đọc được thì chỉ giữ được bản cũ", () => {
  const picked = { worktree: TREE, label: "a.ts", first: 8, lines: ["old line"], file: "a.ts" };
  const stale = (item: Props) => draw(screens.StaleContexts, { attachments: [picked], stale: [{ index: 0, ...item }], onKeep: nothing, onUse: nothing });
  const changed = stale({ current: { ...picked, first: 9, lines: ["new line"] } });
  assert.match(changed, /a\.ts:8.*đã đổi từ lúc bạn chọn.*8: old line.*9: new line.*Giữ bản đã chọn.*Dùng bản hiện tại/s);
  const gone = stale({ current: { ...picked, lines: [] } });
  assert.match(gone, /không còn trong tệp/);
  assert.doesNotMatch(gone, /Dùng bản hiện tại/);
  const unreadable = stale({ problem: "permission denied" });
  assert.match(unreadable, /không đọc lại được: permission denied/);
  assert.doesNotMatch(unreadable, /Dùng bản hiện tại/);
});
