import { useState } from "react";
import type { MouseEvent } from "react";
import type { ReviewItem } from "../agentWorkflow";
import type { BranchStatus, Failure, WorktreeChoice, WorktreeList } from "../core";
import { failureReason } from "../core";
import { providerLabel } from "../agentText";
import { needsTrail } from "../branchTrail";
import { count } from "../format";
import { colorOf } from "../worktreeColors";
import { AgentBrandIcon, AgentIcon, BranchIcon, ChevronDownIcon, FileLockIcon, FolderIcon, IconButton, PlusIcon, RefreshIcon, classes } from "../kit";
import { AgentAge, AgentState, BranchTrail, ProviderMark, ReviewMark, agentTip, stateName } from "./AgentParts";
import { FailureNotice } from "./FailureNotice";
import { branchName } from "./ReviewContext";
import type { ShownAgent } from "./useAgents";
import { isActive } from "./useAgents";
import type { Answer } from "./useReview";
import { pendingCount } from "../branchTrail";
import { agentsIn, byRepository, ownTrail } from "./worktrees";

const withoutPrefix = (branch: string) => branch.replace(/^agent\//, "");

export interface WorktreeTreeProps {
  list: Answer<WorktreeList>;
  failure: Failure | undefined;
  sessions: ShownAgent[];
  branches: BranchStatus[];
  reviews: ReviewItem[];
  selected: string | undefined;
  shownSession: number | undefined;
  onWorktree: (id: string) => void;
  onSession: (session: ShownAgent) => void;
  onReview: (worktree: string) => void;
  onNewAgent: (worktree: WorktreeChoice, anchor: HTMLElement) => void;
  onTreeMenu: (event: MouseEvent, worktree: WorktreeChoice) => void;
  onSessionMenu: (event: MouseEvent, session: ShownAgent) => void;
}

export function WorktreeListFailure({ list }: { list: Answer<WorktreeList> }) {
  if (!list.failure) return null;
  const label = "Đọc lại danh sách worktree — " + failureReason(list.failure);
  return (
    <div className="ws-list-failure">
      <FailureNotice title="Chưa liệt kê được worktree" failure={list.failure} />
      <IconButton label={label} data-tip={label} data-tip-side="right" onClick={list.reload} disabled={list.isBusy}>
        <RefreshIcon />
      </IconButton>
    </div>
  );
}

export function WorktreeTree({ list, failure, sessions, branches, reviews, selected, shownSession, onWorktree, onSession, onReview, onNewAgent, onTreeMenu, onSessionMenu }: WorktreeTreeProps) {
  const [folded, setFolded] = useState<Set<string>>(new Set());
  const worktrees = list.data?.worktrees ?? [];
  const order = worktrees.flatMap(({ id }) => (id === null ? [] : [id]));
  const elsewhere = sessions.filter((session) => !worktrees.some((item) => item.path === session.worktree));
  const toggle = (name: string) =>
    setFolded((names) => {
      const next = new Set(names);
      if (!next.delete(name)) next.add(name);
      return next;
    });

  const trailOf = (status: BranchStatus | undefined) => status && needsTrail(status) && <BranchTrail status={status} branch={withoutPrefix(status.start?.branch ?? "HEAD")} shorten={withoutPrefix} />;
  const row = (session: ShownAgent) => {
    const review = reviews.find((item) => item.session.id === session.id);
    return (
      <li key={session.id} className="aw-row">
        <button
          type="button"
          className="ws-session"
          aria-current={session.id === shownSession || undefined}
          aria-label={[session.name, stateName(session), providerLabel(session.provider)].join(", ")}
          data-tip={agentTip(session)}
          data-tip-side="right"
          onClick={() => onSession(session)}
          onContextMenu={(event) => onSessionMenu(event, session)}
        >
          <AgentState session={session} />
          <span className="ws-session-text">
            <span className="ws-session-name">
              <AgentBrandIcon family={session.family} size={14} />
              <b>{session.name}</b>
              <ProviderMark provider={session.provider} />
            </span>
            <AgentAge session={session} />
            {trailOf(ownTrail(session, sessions, branches))}
          </span>
        </button>
        {review && <ReviewMark reason={review.reason} onOpen={() => onReview(session.worktree)} />}
      </li>
    );
  };

  return (
    <div className="ws-tree">
      <WorktreeListFailure list={list} />
      {failure && <FailureNotice title="Chưa đọc được agent" failure={failure} />}
      {byRepository(worktrees).map((group) => {
        const isFolder = group.worktrees.every(({ kind }) => kind === "folder");
        const isOpen = isFolder || !folded.has(group.name);
        return (
          <section key={group.name} aria-label={group.name} data-folder={isFolder || undefined}>
            {!isFolder && <button type="button" className="ws-repository" aria-expanded={isOpen} onClick={() => toggle(group.name)}><ChevronDownIcon /><b data-tip-overflow="">{group.name}</b></button>}
            {isOpen && (
              <ul>
                {group.worktrees.map((item) => {
                  const inside = agentsIn(item, sessions);
                  const active = inside.filter(isActive).length;
                  const status = branches.find(({ worktree }) => worktree === item.path);
                  const pending = pendingCount(item, status);
                  const secrets = status?.secrets ?? [];
                  return (
                    <li key={item.path}>
                      <div className={classes("ws-worktree", item.id !== null && item.id === selected && "ws-worktree-current")}>
                        <button
                          type="button"
                          aria-current={(item.id !== null && item.id === selected) || undefined}
                          aria-disabled={item.id === null || undefined}
                          aria-label={[branchName(item), pending > 0 && `${count(pending)} tệp thay đổi`, active > 1 && `${active} agent`, secrets.length > 0 && `${secrets.length} secret chưa ignore`].filter(Boolean).join(", ")}
                          data-tip={item.id === null ? `Ngoài thư mục đang mở hoặc đã bị xoá\n${item.path}` : item.path}
                          data-tip-side="right"
                          data-tree-color={item.id === null ? undefined : colorOf(item.id, order)}
                          onClick={() => item.id !== null && onWorktree(item.id)}
                          onContextMenu={(event) => (item.id === null ? event.preventDefault() : onTreeMenu(event, item))}
                        >
                          {item.kind === "folder" ? <FolderIcon /> : <BranchIcon />}
                          <span>{branchName(item)}</span>
                          {active > 1 && item.kind !== "folder" && (
                            <em className="ws-agents" data-tip={`${active} agent đang chạy trong cây này`}>
                              <AgentIcon />
                              {active}
                            </em>
                          )}
                          {secrets.length > 0 && <em className="ws-secret" data-tip={`Secret chưa ignore:\n${secrets.join("\n")}`}><FileLockIcon />{count(secrets.length)}</em>}
                          {pending > 0 && <em data-tip={`${count(pending)} tệp thay đổi`}>{count(pending)}</em>}
                        </button>
                        {item.id !== null && (
                          <IconButton label="Phiên agent mới" shortcut={item.id === selected ? "⌘N" : undefined} data-new-agent={item.id} onClick={(event) => onNewAgent(item, event.currentTarget)}>
                            <PlusIcon />
                          </IconButton>
                        )}
                      </div>
                      {item.kind === "folder" && active > 1 && <p className="ws-shared" role="note" data-tip={`${active} agent dùng chung tệp`}><AgentIcon /><span>{active} agent dùng chung tệp</span></p>}
                      {inside.length > 1 && trailOf(branches.find(({ worktree }) => worktree === item.path))}
                      {inside.length > 0 && <ul>{inside.map(row)}</ul>}
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        );
      })}
      {elsewhere.length > 0 && (
        <section aria-label="Ngoài thư mục đang mở">
          <h3>Ngoài thư mục đang mở</h3>
          <ul>{elsewhere.map(row)}</ul>
        </section>
      )}
      {(list.data?.unreadable ?? []).map((item) => (
        <p key={item.path} className="ws-unreadable" data-tip={`${item.reason}\n${item.path}`} data-tip-side="right">
          {item.path.split("/").at(-1)}
        </p>
      ))}
      {(list.data?.skipped ?? 0) > 0 && (
        <p className="ws-unreadable" data-tip="Bỏ qua: symlink hoặc repo không đọc được" data-tip-side="right">
          Không hiện {count(list.data!.skipped)}
        </p>
      )}
    </div>
  );
}
