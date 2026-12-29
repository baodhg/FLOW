import assert from "node:assert/strict";
import { test } from "node:test";
import { NO_TABS, addTab, panesOf, splitPane } from "./terminalLayout.ts";
import { openTab, tabKey, tabsOf } from "./workspaceLayout.ts";
import { EMPTY_WORKSPACE, centreSet, isWorkspaceState, panelSet, setOf, settled, terminalToCentre, terminalToPanel, withPane, withAgents, withPast, withRunning, withSet, withoutWorktree } from "./workspaceState.ts";
import type { WorkspaceState } from "./workspaceState.ts";

const panel = panelSet(".");
const started = (panes: string[], worktree = "."): WorkspaceState =>
  panes.reduce((state, pane) => withSet(withPane(state, pane, worktree), panelSet(worktree), (set) => addTab(set, pane)), EMPTY_WORKSPACE);
const keys = (state: WorkspaceState) => tabsOf(state.centre).map(tabKey);

test("đưa terminal lên giữa rồi trả về khung dưới giữ nguyên các ô", () => {
  const split = withSet(withPane(started(["a", "b"]), "c", "."), panel, (set) => splitPane(set, "b", "row", "c"));
  const raised = terminalToCentre(split, ".", "b");
  assert.deepEqual(keys(raised), ["terminal:b"]);
  assert.deepEqual(setOf(raised, panel), addTab(NO_TABS, "a"));
  assert.deepEqual(panesOf(setOf(raised, centreSet("b")).tabs[0]!.tree), ["b", "c"]);
  const lowered = terminalToPanel(raised, "b");
  assert.deepEqual(keys(lowered), []);
  assert.deepEqual(setOf(lowered, panel), setOf(split, panel));
  assert.equal(centreSet("b") in lowered.terminals.sets, false);
});

test("hết ô thì tab terminal ở giữa đóng theo, đóng tab thì ô cũng hết", () => {
  const raised = terminalToCentre(started(["a"]), ".", "a");
  const noPane = settled(withSet(raised, centreSet("a"), () => NO_TABS));
  assert.deepEqual(keys(noPane), []);
  assert.deepEqual(noPane.terminals, { sets: {}, folders: {} });
  const noTab = settled({ ...raised, centre: EMPTY_WORKSPACE.centre });
  assert.deepEqual(noTab.terminals, { sets: {}, folders: {} });
});

test("xoá worktree thì đóng mọi tab và terminal của nó, giữ phần của worktree khác", () => {
  const both = withSet(withPane(started(["a"]), "b", "/w/one"), panelSet("/w/one"), (set) => addTab(set, "b"));
  const centre = [
    { kind: "diff", worktree: "/w/one" },
    { kind: "agent", session: 4, worktree: "/w/one" },
    { kind: "file", path: "a.ts", worktree: "." },
  ].reduce((all, tab) => openTab(all, tab as Parameters<typeof openTab>[1]), both.centre);
  const left = withoutWorktree({ ...both, centre, worktree: "/w/one" }, "/w/one");
  assert.deepEqual(keys(left), ["file:a.ts"]);
  assert.deepEqual(left.terminals, started(["a"]).terminals);
  assert.equal(left.worktree, undefined);
});

test("chỉ nhận trạng thái đã lưu khi mọi ô terminal có thư mục", () => {
  const state = terminalToCentre(started(["a", "b"]), ".", "b");
  assert.ok(isWorkspaceState(JSON.parse(JSON.stringify(state))));
  assert.ok(isWorkspaceState(EMPTY_WORKSPACE));
  for (const broken of [null, {}, { ...state, centre: {} }, { ...state, worktree: 3 }, { ...state, terminals: { ...state.terminals, folders: { a: "." } } }, { ...state, terminals: { sets: { x: 1 }, folders: {} } }]) {
    assert.equal(isWorkspaceState(broken), false, JSON.stringify(broken));
  }
});

test("tab agent chỉ giữ khi phiên còn và đúng cây, số phiên dùng lại ở cây khác thì đóng", () => {
  const tabs = [
    { kind: "agent", session: 1, worktree: "." },
    { kind: "agent", session: 2, worktree: "/w/two" },
    { kind: "agent", session: 3, worktree: "/w/three" },
    { kind: "diff", worktree: "." },
    { kind: "command", terminal: 7, worktree: "/w/two" },
    { kind: "command", terminal: 8, worktree: "/w/two" },
  ];
  const state = { ...EMPTY_WORKSPACE, centre: tabs.reduce((all, tab) => openTab(all, tab as Parameters<typeof openTab>[1]), EMPTY_WORKSPACE.centre) };
  const kept = withAgents(state, new Map([[1, ["/w/other"]], [2, ["/w/link", "/w/two"]]]), new Map([[7, ["/w/two"]]]));
  assert.ok(isWorkspaceState(JSON.parse(JSON.stringify(kept))));
  assert.deepEqual(keys(kept), ["diff:.", "agent:2", "command:7"]);
  assert.equal(withAgents(kept, new Map([[2, ["/w/two"]]]), new Map([[7, ["/w/two"]]])), kept);
});

test("tab phiên cũ của lần chạy trước bị đóng, tab mở trong lần này được giữ", () => {
  const centre = openTab(openTab(EMPTY_WORKSPACE.centre, { kind: "history", session: "cũ", worktree: "." }), { kind: "history", session: "mới", worktree: "." });
  const state = { ...EMPTY_WORKSPACE, centre };
  assert.deepEqual(keys(withPast(state, new Set(["mới"]))), ["history:mới"]);
  assert.equal(withPast(state, new Set(["cũ", "mới"])), state);
});

test("shell đang chạy mà bố cục không có tab thì thêm tab vào khung dưới của đúng cây, không đổi tab đang xem", () => {
  const raised = terminalToCentre(started(["a", "b"]), ".", "b");
  const found = withRunning(raised, [
    { path: ".", pane: "a" },
    { path: ".", pane: "b" },
    { path: ".", pane: "c" },
    { path: "/w/one", pane: "d" },
  ]);
  assert.deepEqual(setOf(found, panel), { ...addTab(addTab(NO_TABS, "a"), "c"), current: "a" });
  assert.deepEqual(setOf(found, panelSet("/w/one")), addTab(NO_TABS, "d"));
  assert.deepEqual(keys(found), keys(raised));
  assert.ok(isWorkspaceState(found));
  assert.equal(withRunning(found, [{ path: ".", pane: "c" }]), found);
});
