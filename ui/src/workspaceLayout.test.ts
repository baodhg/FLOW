import assert from "node:assert/strict";
import { test } from "node:test";
import { EMPTY_CENTRE, activeTab, closeTab, groupOf, isCentre, keepTabs, moveTab, moveToSide, openTab, resizeGroups, selectTab, splitGroup, tabKey, tabsOf, tabsToClose } from "./workspaceLayout.ts";
import type { Centre, WorkTab } from "./workspaceLayout.ts";

const agent = (session: number): WorkTab => ({ kind: "agent", session, worktree: "." });
const file = (path: string, isPreview = false): WorkTab => ({ kind: "file", path, worktree: ".", isPreview });
const diff: WorkTab = { kind: "diff", worktree: "." };
const open = (tabs: WorkTab[], start: Centre = EMPTY_CENTRE) => tabs.reduce((centre, tab) => openTab(centre, tab), start);
const names = (centre: Centre) => Object.fromEntries(Object.entries(centre.groups).map(([id, group]) => [id, group.tabs.map(tabKey)]));

test("mở tab thì thêm sau tab đang đứng, mở lại thì chỉ chọn", () => {
  const centre = open([agent(1), agent(2)]);
  const first = selectTab(centre, tabKey(agent(1)));
  const three = openTab(first, diff);
  assert.deepEqual(names(three), { main: ["agent:1", "diff:.", "agent:2"] });
  assert.equal(tabKey(activeTab(openTab(three, agent(2)))!), "agent:2");
  assert.deepEqual(names(openTab(three, agent(2))), names(three));
});

test("đang đứng ở cây khác thì tab mới đứng liền sau tab cuối của cây mình", () => {
  const at = (session: number, worktree: string): WorkTab => ({ kind: "agent", session, worktree });
  const centre = open([at(1, "a"), at(2, "b"), at(3, "b")]);
  assert.deepEqual(names(openTab(centre, at(4, "a"))), { main: ["agent:1", "agent:4", "agent:2", "agent:3"] });
  assert.deepEqual(names(openTab(selectTab(centre, "agent:2"), at(5, "b"))), { main: ["agent:1", "agent:2", "agent:5", "agent:3"] });
  assert.deepEqual(names(openTab(centre, at(6, "c"))), { main: ["agent:1", "agent:2", "agent:3", "agent:6"] });
});

test("tệp xem lướt được thay bằng tệp xem lướt kế tiếp, tệp đã ghim thì giữ", () => {
  const browsing = open([file("a.ts", true), file("b.ts", true)]);
  assert.deepEqual(names(browsing), { main: ["file:b.ts"] });
  const pinned = openTab(browsing, file("b.ts"));
  assert.deepEqual(names(openTab(pinned, file("c.ts", true))), { main: ["file:b.ts", "file:c.ts"] });
  assert.deepEqual(names(openTab(openTab(pinned, file("b.ts", true)), file("c.ts", true))), { main: ["file:b.ts", "file:c.ts"] });
});

test("chia nhóm thì tab đang đứng sang nhóm mới; nhóm một tab thì nhóm mới để trống", () => {
  const two = splitGroup(open([agent(1), diff]), "row", "g2");
  assert.deepEqual(two.tree, { direction: "row", ratio: 0.5, first: "main", second: "g2" });
  assert.deepEqual(names(two), { main: ["agent:1"], g2: ["diff:."] });
  assert.equal(two.active, "g2");
  const empty = splitGroup(open([agent(1)]), "column", "g2");
  assert.deepEqual(names(empty), { main: ["agent:1"], g2: [] });
});

test("đóng tab cuối của một nhóm thì nhóm bên cạnh lấy lại chỗ, nhóm cuối cùng thì ở lại", () => {
  const two = splitGroup(open([agent(1), diff]), "row", "g2");
  const one = closeTab(two, "diff:.");
  assert.equal(one.tree, "main");
  assert.equal(one.active, "main");
  assert.deepEqual(names(closeTab(one, "agent:1")), { main: [] });
});

test("đóng tab đang đứng thì sang tab kế bên, đóng tab khác thì đứng yên", () => {
  const three = open([agent(1), agent(2), agent(3)]);
  assert.equal(tabKey(activeTab(closeTab(selectTab(three, "agent:2"), "agent:2"))!), "agent:3");
  assert.equal(tabKey(activeTab(closeTab(three, "agent:3"))!), "agent:2");
  assert.equal(tabKey(activeTab(closeTab(three, "agent:1"))!), "agent:3");
});

test("kéo tab sang nhóm khác đúng vị trí, nhóm nguồn trống thì mất", () => {
  const two = splitGroup(open([agent(1), agent(2), diff]), "row", "g2");
  const moved = moveTab(two, "agent:2", "g2", 0);
  assert.deepEqual(names(moved), { main: ["agent:1"], g2: ["agent:2", "diff:."] });
  assert.equal(moved.active, "g2");
  const last = moveTab(moved, "agent:1", "g2", 2);
  assert.deepEqual(names(last), { g2: ["agent:2", "diff:.", "agent:1"] });
  assert.equal(last.tree, "g2");
});

test("đổi thứ tự trong cùng nhóm tính vị trí theo hàng tab đang thấy", () => {
  const three = open([agent(1), agent(2), agent(3)]);
  assert.deepEqual(names(moveTab(three, "agent:1", "main", 2)), { main: ["agent:2", "agent:1", "agent:3"] });
  assert.deepEqual(names(moveTab(three, "agent:3", "main", 0)), { main: ["agent:3", "agent:1", "agent:2"] });
  assert.deepEqual(names(moveTab(three, "agent:2", "main", 2)), names(three));
});

test("thả tab vào một cạnh thì tạo nhóm mới ở cạnh đó", () => {
  const two = open([agent(1), diff]);
  assert.deepEqual(moveToSide(two, "diff:.", "main", "left", "g2").tree, { direction: "row", ratio: 0.5, first: "g2", second: "main" });
  assert.deepEqual(moveToSide(two, "diff:.", "main", "down", "g2").tree, { direction: "column", ratio: 0.5, first: "main", second: "g2" });
  const alone = open([diff]);
  assert.equal(moveToSide(alone, "diff:.", "main", "right", "g2"), alone);
});

test("bỏ tab không còn dùng được thì nhóm trống cũng mất", () => {
  const two = splitGroup(open([agent(1), diff]), "row", "g2");
  const kept = keepTabs(two, (tab) => tab.kind !== "agent");
  assert.deepEqual(names(kept), { g2: ["diff:."] });
  assert.equal(kept.tree, "g2");
  assert.equal(groupOf(kept, "agent:1"), undefined);
  assert.equal(keepTabs(kept, () => true), kept);
});

test("diff của một nhánh là tab riêng bên cạnh diff của worktree, mở lại thì về đúng tab đó", () => {
  const branch: WorkTab = { kind: "diff", worktree: ".", branch: "feat/x" };
  const both = openTab(open([diff]), branch);
  assert.deepEqual(names(both), { main: ["diff:.", 'branch:[".","feat/x"]'] });
  assert.deepEqual(names(openTab(both, branch)), names(both));
  assert.ok(isCentre(JSON.parse(JSON.stringify(both))));
  assert.equal(isCentre(JSON.parse(JSON.stringify(both).replace('"branch":"feat/x"', '"branch":1'))), false);
});

test("đổi cỡ hai nhóm có chặn dưới và chặn trên", () => {
  const two = splitGroup(open([agent(1), diff]), "row", "g2");
  assert.deepEqual(resizeGroups(two, [], 0.99).tree, { direction: "row", ratio: 0.9, first: "main", second: "g2" });
});

test("chỉ nhận cách sắp xếp đã lưu khi cây nhóm và danh sách tab khớp nhau", () => {
  const two = splitGroup(open([agent(1), diff, file("a.ts")]), "row", "g2");
  assert.ok(isCentre(JSON.parse(JSON.stringify(two))));
  assert.ok(isCentre(EMPTY_CENTRE));
  for (const broken of [
    null,
    {},
    { ...two, active: "gone" },
    { ...two, tree: "main" },
    { ...two, tree: { direction: "row", ratio: 0.5, first: "main", second: "main" } },
    { ...two, tree: { direction: "row", ratio: 5, first: "main", second: "g2" } },
    { ...two, groups: { ...two.groups, g2: { tabs: [{ kind: "file" }], current: undefined } } },
    { ...two, groups: { ...two.groups, g2: { tabs: [diff, diff], current: "diff:." } } },
    { ...two, groups: { ...two.groups, main: { tabs: [agent(1)], current: "agent:9" } } },
  ]) assert.equal(isCentre(broken), false, JSON.stringify(broken));
});

test("đóng tab khác, đóng bên phải và đóng cả cây chỉ tính trong nhóm của tab được bấm", () => {
  const at = (session: number, worktree: string): WorkTab => ({ kind: "agent", session, worktree });
  const two = splitGroup(open([at(1, "a"), at(2, "b"), at(3, "a"), at(4, "b")]), "row", "g2");
  const keys = (tabs: WorkTab[]) => tabs.map(tabKey);
  assert.deepEqual(keys(tabsToClose(two, "agent:2", "others")), ["agent:1", "agent:3"]);
  assert.deepEqual(names(two), { main: ["agent:1", "agent:3", "agent:2"], g2: ["agent:4"] });
  assert.deepEqual(keys(tabsToClose(two, "agent:1", "right")), ["agent:3", "agent:2"]);
  assert.deepEqual(keys(tabsToClose(two, "agent:2", "right")), []);
  assert.deepEqual(keys(tabsToClose(two, "agent:3", "tree")), ["agent:1", "agent:3"]);
  assert.deepEqual(keys(tabsToClose(two, "agent:9", "others")), []);
});

test("phiên cũ mở ở tab xem tạm, phiên sau thay phiên trước, giữ lại thì không bị thay", () => {
  const past = (session: string, isPreview = true): WorkTab => ({ kind: "history", session, worktree: "a", isPreview });
  const two = openTab(openTab(EMPTY_CENTRE, past("one")), past("two"));
  assert.deepEqual(tabsOf(two).map(tabKey), ["history:two"]);
  const kept = openTab(openTab(two, past("two", false)), past("three"));
  assert.deepEqual(tabsOf(kept).map(tabKey), ["history:two", "history:three"]);
  assert.equal(isCentre(kept), true);
});

test("bản HEAD của một tệp là tab riêng, không thay tab của tệp trên đĩa", () => {
  const head: WorkTab = { kind: "file", path: "a.ts", worktree: ".", revision: "HEAD" };
  assert.notEqual(tabKey(file("a.ts")), tabKey(head));
  assert.deepEqual(tabsOf(openTab(openTab(EMPTY_CENTRE, file("a.ts")), head)), [file("a.ts"), head]);
});
