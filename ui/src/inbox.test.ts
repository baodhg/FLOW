import test from "node:test";
import assert from "node:assert/strict";
import type { InboxItem, WorktreeChoice } from "./core.ts";
import { arrivals, mergeToasts, filterInbox, kindLabel, mutedChoices, treeLabel, unreadIds } from "./inbox.ts";
import { setLanguage } from "./language.ts";

setLanguage("vi");

const item = (id: number, kind: InboxItem["kind"], at: number, read = false): InboxItem => ({ id, kind, at, read, agent: "claude", worktree: "/work/flow", branch: "main", session: id });
const tree = (path: string, repository: string): WorktreeChoice => ({ id: path, path, repository, base_branch: "main", branch: "main", changed: 0, untracked: 0, upstream: null, is_upstream_gone: false, ahead: 0, behind: 0 });

const items = [item(1, "failed", 10), item(2, "done", 20, true), item(3, "waiting", 30), item(4, "done", 30)];
const ids = (list: InboxItem[]) => list.map(({ id }) => id);

test("lọc hộp tin theo loại và xếp mới nhất trước", () => {
  assert.deepEqual(ids(filterInbox(items, "all")), [4, 3, 2, 1]);
  assert.deepEqual(ids(filterInbox(items, "waiting")), [3]);
  assert.deepEqual(ids(filterInbox(items, "done")), [4, 2]);
  assert.deepEqual(ids(filterInbox(items, "failed")), [1]);
});

test("mục chưa đọc và tên từng loại", () => {
  assert.deepEqual(unreadIds(items), [1, 3, 4]);
  assert.deepEqual((["waiting", "done", "failed"] as const).map(kindLabel), ["Chờ bạn", "Xong", "Lỗi"]);
});

test("lần đọc đầu không báo mục cũ, các lần sau chỉ báo mục mới chưa đọc", () => {
  assert.deepEqual(arrivals(undefined, items), []);
  assert.deepEqual(ids(arrivals([], items)), [1, 3, 4]);
  assert.deepEqual(ids(arrivals(items.slice(0, 2), items)), [3, 4]);
  assert.deepEqual(arrivals(items, items), []);
  assert.deepEqual(ids(arrivals(items.slice(0, 3), items.slice(2))), [4]);
});

test("tên cây ghi repo kèm thư mục, cây không còn thì ghi tên thư mục", () => {
  const trees = [tree("/work/flow", "flow"), tree("/trees/inbox", "flow")];
  assert.equal(treeLabel("/work/flow", trees), "flow");
  assert.equal(treeLabel("/trees/inbox", trees), "flow/inbox");
  assert.equal(treeLabel("/trees/gone", trees), "gone");
});

test("cây đã tắt tiếng mà không còn trong danh sách vẫn bật lại được", () => {
  const trees = [tree("/work/flow", "flow")];
  assert.deepEqual(mutedChoices(trees, ["/trees/gone", "/work/flow"]), ["/work/flow", "/trees/gone"]);
});

test("bản mới có loại riêng và chỉ báo một lần cho mỗi phiên bản", () => {
  const release = { ...item(0, "release", 50), version: "8.4.2", session: null };
  assert.equal(kindLabel(release.kind), "Bản mới");
  assert.deepEqual(arrivals(items, [...items, release]), [release]);
  assert.deepEqual(arrivals([...items, release], [release]), []);
  const next = { ...release, version: "8.4.3" };
  assert.deepEqual(arrivals([release], [next]), [next]);
});

test("bản phát hành kế tiếp thay thông báo nổi đang hiện", () => {
  const first = { ...item(0, "release", 50), version: "8.4.2", session: null };
  const next = { ...first, version: "8.4.3" };
  const fresh = arrivals([first], [next]);
  assert.deepEqual(mergeToasts([first], [next], fresh), [next]);
  assert.deepEqual(mergeToasts([next], [], []), []);
});
