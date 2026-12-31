import assert from "node:assert/strict";
import { test } from "node:test";
import { agentName, sessionHostLimit, takenBranch, agentNote, isCloudProvider, pastedText, providerLabel, runningTime, sessionModel, sessionModelTip, isModelInUse } from "./agentText.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

test("thời gian chạy gọn và luôn thấy hai đơn vị lớn nhất", () => {
  assert.equal(runningTime(8), "0:08");
  assert.equal(runningTime(754), "12:34");
  assert.equal(runningTime(3_725), "1:02:05");
});

test("nhãn nhà cung cấp nói rõ mã đi đâu", () => {
  assert.equal(providerLabel("Anthropic"), "Gửi mã tới Anthropic");
  assert.equal(providerLabel("local"), "Chạy tại máy");
  assert.equal(providerLabel(" Tại máy "), "Chạy tại máy");
});

test("nhà cung cấp ngoài máy là đám mây, tại máy là cục bộ", () => {
  assert.equal(isCloudProvider("OpenAI"), true);
  assert.equal(isCloudProvider("local"), false);
  assert.equal(isCloudProvider(" Tại máy "), false);
});

test("tên gợi ý chưa trùng nhánh hay thư mục nào", () => {
  assert.equal(agentName("claude", []), "claude-1");
  assert.equal(agentName("claude", ["agent/claude-1", "main", "/w/claude-2"]), "claude-3");
  assert.equal(agentName("Claude Code!", []), "Claude-Code-1");
});

test("chữ gửi cho agent nằm trọn trong một lần dán, không mang phím điều khiển", () => {
  assert.equal(pastedText("a\nb\tc"), "\x1b[200~a\nb\tc\x1b[201~");
  assert.equal(pastedText("a\x1b[201~\rrm -rf\x03\x7f\u009bx"), "\x1b[200~a[201~\nrm -rfx\x1b[201~");
  assert.equal(pastedText("a\r\nb"), "\x1b[200~a\nb\x1b[201~");
});

test("chỉ agent không tìm thấy chương trình mới có dòng chữ, còn lại là ký hiệu nhà cung cấp", () => {
  assert.equal(agentNote({ program_found: true }), undefined);
  assert.equal(agentNote({ program_found: false }), "Không tìm thấy chương trình trong PATH");
});

test("lỗi trùng nhánh cho biết tên nhánh để gợi ý tên kế tiếp", () => {
  assert.equal(takenBranch("branch agent/claude-1 already exists"), "agent/claude-1");
  assert.equal(takenBranch("cannot create worktree"), undefined);
  assert.equal(agentName("claude", [takenBranch("branch agent/claude-1 already exists")!]), "claude-2");
});

test("model đang tải dùng lượt chờ còn lại của máy chủ và chỉ cho thử lại khi hết giờ", async () => {
  const { launchAdvice } = await import("./agentText.ts");
  const recovery = { action: "retry_launch", retry_delays_seconds: [15, 45], requires_confirmation: true } as const;
  const advice = launchAdvice("model_loading", recovery, 1000, 10501);
  assert.equal(advice?.seconds, 6);
  assert.equal(advice?.confirm, true);
  assert.equal(launchAdvice("model_unreachable", recovery, 1000, 16000)?.seconds, 0);
  assert.equal(launchAdvice("model_loading", { ...recovery, requires_confirmation: false }, 1000, 17000)?.confirm, false);
});

test("không đề nghị thử lại khi thiếu chỉ dẫn, hết lượt hoặc phải kiểm tra phiên", async () => {
  const { launchAdvice } = await import("./agentText.ts");
  const recovery = { action: "review_launch", retry_delays_seconds: [], requires_confirmation: true } as const;
  assert.equal(launchAdvice("model_loading", undefined, 0, 0), undefined);
  assert.equal(launchAdvice("model_loading", recovery, 0, 0)?.seconds, undefined);
  assert.equal(launchAdvice("model_loading", { ...recovery, action: "retry_launch" }, 0, 0)?.seconds, undefined);
  assert.equal(launchAdvice("model_unreachable", { ...recovery, action: "inspect_session", retry_delays_seconds: [5] }, 0, 0)?.seconds, undefined);
  assert.equal(launchAdvice("internal", { ...recovery, action: "retry_launch", retry_delays_seconds: [5] }, 0, 0)?.seconds, undefined);
});

test("model của phiên hiện đúng thứ agent đang dùng và nói rõ khi mới chỉ là yêu cầu", () => {
  const chosen = { speed: "inherit" as const, permission: null };
  const inUse = { selection: { ...chosen, model: "Sonnet 5.6", effort: "medium", model_origin: "in_use" as const, effort_origin: "in_use" as const } };
  const asked = { selection: { ...chosen, model: "haiku", effort: null, model_origin: "requested" as const, effort_origin: "requested" as const } };
  assert.equal(sessionModel(inUse), "Sonnet 5.6 · medium");
  assert.equal(sessionModelTip(inUse), "Model đang dùng: Sonnet 5.6 · medium");
  assert.equal(sessionModel(asked), "haiku");
  assert.equal(sessionModelTip(asked), "Model yêu cầu lúc mở: haiku");
  assert.equal(sessionModel({ selection: { ...chosen, model: null, effort: null, model_origin: "requested" as const, effort_origin: "requested" as const } }), undefined);
  assert.equal(sessionModelTip({}), undefined);
  const before = { selection: { ...inUse.selection, model_origin: "last_read" as const, effort_origin: "last_read" as const } };
  assert.equal(sessionModel(before), "Sonnet 5.6 · medium");
  assert.equal(sessionModelTip(before), "Model đọc được gần nhất, chưa xác nhận lại: Sonnet 5.6 · medium");
  assert.equal(sessionModelTip({ ...before, selection_error: "cannot read x" }), "Model đọc được gần nhất, chưa xác nhận lại: Sonnet 5.6 · medium\nKhông đọc được model mới nhất: cannot read x");
});

test("phiên do bản cũ giữ thì nói rõ giới hạn, phiên thường và phiên đã kết thúc thì không", () => {
  const limit = "Phiên do bản FLOW cũ mở: không chặn được lệnh đến trễ từ Desk đã bị thay. Phiên mở mới không có giới hạn này.";
  for (const state of ["running", "waiting", "done", "interrupted"] as const) {
    assert.equal(sessionHostLimit({ state, refuses_replaced_desk: false }), limit);
    assert.equal(sessionHostLimit({ state, refuses_replaced_desk: true }), undefined);
  }
  for (const state of ["exited", "stopped", "failed"] as const) assert.equal(sessionHostLimit({ state, refuses_replaced_desk: false }), undefined);
});

test("model và effort có nguồn khác nhau thì nói riêng từng cái", () => {
  const selection = { speed: "inherit" as const, permission: null, model: "haiku", effort: "high", model_origin: "requested" as const, effort_origin: "in_use" as const };
  assert.equal(sessionModel({ selection }), "haiku · high");
  assert.equal(sessionModelTip({ selection }), "Model yêu cầu lúc mở: haiku\nEffort đang dùng: high");
  assert.equal(sessionModelTip({ selection: { ...selection, model: null } }), "Effort đang dùng: high");
  assert.equal(sessionModelTip({ selection: { ...selection, effort: null } }), "Model yêu cầu lúc mở: haiku");
  assert.equal(isModelInUse({ selection }), false);
  assert.equal(isModelInUse({ selection: { ...selection, model_origin: "in_use" } }), true);
  assert.equal(isModelInUse({ selection: { ...selection, model_origin: "in_use", effort: null, effort_origin: "requested" } }), true);
});
