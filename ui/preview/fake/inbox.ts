import type { UpdateStatus, InboxItem, InboxSettings, InboxState } from "../../src/core";

const MINUTE = 60_000;
const ago = (minutes: number) => Date.now() - minutes * MINUTE;
const item = (id: number, minutes: number, kind: InboxItem["kind"], agent: string, worktree: string, session: number | null, read = false): InboxItem => ({ id, kind, agent, family: agent === "claude" || agent === "codex" ? agent : null, worktree, session, read, branch: "main", at: ago(minutes) });

let state: InboxState = {
  items: [
    item(1, 1500, "done", "codex", "/preview/worktrees/removed", null, true),
    item(2, 180, "waiting", "claude", "/preview/worktrees/activity-panel", null, true),
    item(3, 24, "done", "claude", "/preview/flow", 3),
    item(4, 11, "failed", "codex", "/preview/worktrees/activity-panel", 4),
    item(5, 3, "waiting", "codex", "/preview/worktrees/model-probe", 2),
  ],
  dropped: 12,
  problems: [],
};
let settings: InboxSettings = { waiting: true, done: true, failed: true, muted_worktrees: [] };
let page: { onmessage: (state: InboxState) => void } | undefined;

const publish = (next: InboxState) => {
  state = next;
  page?.onmessage(state);
};

let updates: UpdateStatus = { current: "1.4.0", enabled: true, checked_at_ms: null, latest: null, available: false, reason: null };

export const handlers: Record<string, (input: Record<string, unknown>) => unknown> = {
  read_update_settings: () => updates,
  set_update_checks: ({ enabled }) => {
    updates = { ...updates, enabled: Boolean(enabled), checked_at_ms: null, latest: null, available: false };
    if (!enabled) publish({ ...state, items: state.items.filter((entry) => entry.kind !== "release") });
    return updates;
  },
  check_for_updates: () => {
    if (!updates.enabled) return updates;
    updates = { ...updates, checked_at_ms: Date.now(), latest: "1.5.0", available: true };
    if (!state.items.some((entry) => entry.kind === "release")) {
      publish({ ...state, items: [...state.items, { ...item(0, 0, "release", "", "", null), version: "1.5.0" }] });
    }
    return updates;
  },
  open_release: () => null,
  watch_inbox: ({ output }) => {
    page = output as typeof page;
    publish(state);
    setTimeout(() => publish({ ...state, items: [...state.items, item(6, 0, "waiting", "claude", "/preview/worktrees/activity-panel", 1)] }), 3000);
    return null;
  },
  mark_inbox_read: ({ ids }) => {
    publish({ ...state, items: state.items.map((entry) => ((ids as number[]).includes(entry.id) ? { ...entry, read: true } : entry)) });
    return null;
  },
  inbox_settings: () => settings,
  save_inbox_settings: (input) => (settings = input.settings as InboxSettings),
};
