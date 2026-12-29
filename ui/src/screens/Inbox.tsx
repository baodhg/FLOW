import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import type { InboxItem, WorktreeChoice } from "../core";
import { count, exactTime, shortAge } from "../format";
import { filterInbox, kindLabel, treeLabel, unreadIds } from "../inbox";
import type { InboxFilter } from "../inbox";
import { AgentBrandIcon, BellIcon, CloseIcon, IconButton, QuestionIcon, RefreshIcon, StatusIcon } from "../kit";
import { useDismiss } from "./useDismiss";
import type { InboxFeed } from "./useInbox";
import { t } from "../language";
import "./inbox.css";

const EDGE = 8;
const WIDTH = 352;
const TOAST_MS = 6000;
const FILTERS: InboxFilter[] = ["all", "waiting", "done", "failed", "release"];

interface InboxProps {
  feed: InboxFeed;
  trees: WorktreeChoice[];
  onOpen: (item: InboxItem) => void;
}

function KindIcon({ kind }: Pick<InboxItem, "kind">) {
  return (
    <span className="ib-kind" data-kind={kind} role="img" aria-label={kindLabel(kind)} data-tip={kindLabel(kind)}>
      {kind === "release" ? <RefreshIcon /> : kind === "waiting" ? <QuestionIcon /> : <StatusIcon state={kind} />}
    </span>
  );
}

function ItemText({ item, trees }: Pick<InboxProps, "trees"> & { item: InboxItem }) {
  if (item.kind === "release") return <><strong>FLOW v{item.version}</strong><code>{t("openTheReleaseOnGithub")}</code></>;
  return (
    <>
      <strong>
        <AgentBrandIcon family={item.family} size={13} />
        <span>{item.agent}</span>
      </strong>
      <code data-tip={[item.branch, item.worktree].join("\n")}>{treeLabel(item.worktree, trees)}</code>
    </>
  );
}

export function InboxBell({ feed, trees, onOpen }: InboxProps) {
  const [spot, setSpot] = useState<{ top: number; left: number }>();
  const [filter, setFilter] = useState<InboxFilter>("all");
  const anchor = useRef<HTMLDivElement>(null);
  const unread = unreadIds(feed.items);
  const shown = filterInbox(feed.items, filter);
  useDismiss(anchor, spot !== undefined, () => setSpot(undefined));

  const toggle = (bell: HTMLElement) => {
    const { top, left } = bell.getBoundingClientRect();
    setSpot(spot ? undefined : { top: Math.max(EDGE, top), left: Math.max(EDGE, left - WIDTH - 6) });
  };

  return (
    <div className="ib-anchor" ref={anchor}>
      <IconButton className="ib-bell" label={t("notificationsCountUnread", { count: count(unread.length) })} data-tip={t("notifications")} data-tip-side="left" aria-expanded={spot !== undefined} onClick={(event) => toggle(event.currentTarget)}>
        <BellIcon />
        {feed.problems.length > 0 && <StatusIcon state="failed" />}
        {unread.length > 0 && <b>{unread.length > 99 ? "99+" : unread.length}</b>}
      </IconButton>
      {spot && (
        <section className="ib-popover" aria-label={t("notifications")} style={spot}>
          <header className="ib-head">
            <b>{t("notifications")}</b>
            <button type="button" disabled={unread.length === 0} onClick={() => void feed.markRead(unread)}>
              {t("markAllAsRead")}
            </button>
          </header>
          <div className="ib-filters" role="group" aria-label={t("filterInbox")}>
            {FILTERS.map((id) => (
              <button key={id} type="button" aria-pressed={filter === id} onClick={() => setFilter(id)}>
                {id === "all" ? t("all") : kindLabel(id)}
              </button>
            ))}
          </div>
          {feed.problems.map((problem) => (
            <p key={problem.message} className="ib-error" role="alert">
              {[problem.message, ...problem.causes].join(": ")}
            </p>
          ))}
          <div className="ib-list">
            {shown.map((item) => (
              <button
                key={item.id}
                className="ib-item"
                type="button"
                data-read={item.read || undefined}
                onClick={() => {
                  setSpot(undefined);
                  onOpen(item);
                }}
              >
                {!item.read && <i role="img" aria-label={t("unread")} />}
                <KindIcon kind={item.kind} />
                <ItemText item={item} trees={trees} />
                <time data-tip={exactTime(item.at)}>{shortAge(item.at)}</time>
              </button>
            ))}
            {shown.length === 0 && <p className="ib-none">{t("empty")}</p>}
          </div>
          <footer className="ib-foot">
            <span>{t("countUnread", { count: count(unread.length) })}</span>
            {feed.dropped > 0 && <span>{t("countOldItemsDropped", { count: count(feed.dropped) })}</span>}
          </footer>
        </section>
      )}
    </div>
  );
}

function Toast({ item, trees, onOpen, onClose }: { item: InboxItem; trees: WorktreeChoice[]; onOpen: () => void; onClose: (id: number) => void }) {
  useEffect(() => {
    const timer = window.setTimeout(() => onClose(item.id), TOAST_MS);
    return () => window.clearTimeout(timer);
  }, [item.id, onClose]);
  return (
    <div className="ib-toast">
      <button className="ib-toast-open" type="button" onClick={onOpen}>
        <KindIcon kind={item.kind} />
        <ItemText item={item} trees={trees} />
      </button>
      <button className="ib-toast-close" type="button" aria-label={t("closeNotification")} onClick={() => onClose(item.id)}>
        <CloseIcon />
      </button>
    </div>
  );
}

export function InboxToasts({ feed, trees, onOpen, host }: InboxProps & { host: Element | null | undefined }) {
  if (!host) return null;
  return createPortal(
    <aside className="ib-toasts" role="status" aria-label={t("newNotifications")}>
      {feed.toasts.map((item) => (
        <Toast key={item.id} item={item} trees={trees} onOpen={() => onOpen(item)} onClose={feed.dismiss} />
      ))}
    </aside>,
    host,
  );
}
