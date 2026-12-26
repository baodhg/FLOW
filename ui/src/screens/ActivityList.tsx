import { useEffect, useState } from "react";
import { inboxItems } from "../agentWorkflow";
import type { ReviewProgress } from "../agentWorkflow";
import { groupByState, needsAttention, problemOf, treeActivity, unassigned } from "../activity";
import type { TreeActivity } from "../activity";
import { providerLabel } from "../agentText";
import type { BranchStatus, ChangedFile, Failure, WorktreeList } from "../core";
import { count } from "../format";
import { AgentBrandIcon, AgentIcon, Button, ChevronDownIcon, ClockIcon, IconButton, RefreshIcon, SegmentedControl, StatusIcon, WorktreeIcon } from "../kit";
import { AgentAge, AgentState, BranchTrail, ProviderMark, agentTip, stateName } from "./AgentParts";
import { FailureNotice } from "./FailureNotice";
import { HistoryList } from "./HistoryList";
import type { HistoryListProps } from "./HistoryList";
import { PathName, StatusLetter } from "./ReviewFiles";
import { WorktreeTree } from "./WorktreeTree";
import type { WorktreeTreeProps } from "./WorktreeTree";
import type { ShownAgent } from "./useAgents";
import type { Answer } from "./useReview";
import { ownTrail } from "./worktrees";

const SHOWN = 5;
const LOOSE = "loose";
const OMITTED = "Tệp giống bí mật, tệp ẩn, kết quả build, tệp khoá, thư mục hoặc quá 500 tệp. Đếm cho cả cây";
const clock = (milliseconds: number) => new Date(milliseconds).toLocaleTimeString("vi-VN");

interface ActivityListProps {
  list: Answer<WorktreeList>;
  failure: Failure | undefined;
  sessions: ShownAgent[];
  branches: BranchStatus[];
  shownSession: number | undefined;
  onSession: (session: ShownAgent) => void;
  onChange: (worktree: string, path: string) => void;
}

function ChangeRow({ file, others, onOpen }: { file: ChangedFile; others: string[]; onOpen: () => void }) {
  const together = `Cùng chạy lúc đó: ${others.join(", ")}`;
  const tip = [file.path, `Đổi lúc ${clock(file.changed_at)}`, ...(others.length > 0 ? [together] : [])].join("\n");
  return (
    <li>
      <button type="button" className="ac-file" data-tip={tip} data-tip-side="right" onClick={onOpen}>
        <StatusLetter file={{ status: file.status, old_path: null }} />
        <PathName path={file.path} />
        {others.length > 0 && (
          <em role="img" aria-label={together}>
            <AgentIcon />
            {others.length + 1}
          </em>
        )}
      </button>
    </li>
  );
}

interface ChangesProps {
  files: ChangedFile[];
  omitted: number;
  isGuess?: boolean;
  isShown?: boolean;
  othersOf: (file: ChangedFile) => string[];
  onOpen: (path: string) => void;
}

function Changes({ files, omitted, isGuess = false, isShown = false, othersOf, onOpen }: ChangesProps) {
  const [picked, setPicked] = useState<boolean>();
  const [showsAll, setShowsAll] = useState(false);
  if (files.length + omitted === 0) return null;
  const isOpen = picked ?? isShown;
  const shown = showsAll ? files : files.slice(0, SHOWN);
  return (
    <div className="ac-files">
      <button type="button" className="ac-count" aria-expanded={isOpen} onClick={() => setPicked(!isOpen)}>
        <ChevronDownIcon />
        <b>{count(files.length + omitted)} tệp</b>
        {isGuess && (
          <em data-tip="Gán theo agent đang chạy lúc tệp đổi" data-tip-side="right">
            ước đoán
          </em>
        )}
      </button>
      {isOpen && (
        <ul>
          {shown.map((file) => (
            <ChangeRow key={file.path} file={file} others={othersOf(file)} onOpen={() => onOpen(file.path)} />
          ))}
          {files.length > shown.length && (
            <li>
              <button type="button" className="ac-more" onClick={() => setShowsAll(true)}>
                Còn {count(files.length - shown.length)}
              </button>
            </li>
          )}
          {omitted > 0 && (
            <li className="ac-omitted" data-tip={OMITTED} data-tip-side="right">
              Không hiện {count(omitted)}
            </li>
          )}
        </ul>
      )}
    </div>
  );
}

function GroupTitle({ title, tip, total, isOpen, onToggle }: { title: string; tip?: string; total: number; isOpen: boolean; onToggle: () => void }) {
  return (
    <button type="button" className="ws-repository" aria-expanded={isOpen} onClick={onToggle}>
      <ChevronDownIcon />
      <b data-tip={tip} data-tip-side="right">{title}</b>
      <em className="ac-total">{count(total)}</em>
    </button>
  );
}

function FilesProblem({ error }: { error: NonNullable<TreeActivity["error"]> }) {
  return (
    <p className="ws-problem ac-tree-problem" role="alert" data-tip={[error.message, ...error.causes].join("\n")} data-tip-side="right">
      <StatusIcon state="failed" />
      <span>Chưa đọc được tệp đã đổi: {problemOf(error)}</span>
    </p>
  );
}

export function ActivityList({ list, failure, sessions, branches, shownSession, onSession, onChange }: ActivityListProps) {
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const placeOf = (path: string) => list.data?.worktrees.find((item) => item.path === path);
  const nameOf = (id: number) => sessions.find((session) => session.id === id)?.name ?? `#${id}`;
  const toggle = (group: string) =>
    setClosed((groups) => {
      const next = new Set(groups);
      if (!next.delete(group)) next.add(group);
      return next;
    });
  const loose = unassigned(sessions, branches);

  const row = (session: ShownAgent) => {
    const item = placeOf(session.worktree);
    const { files, omitted, isShared, error } = treeActivity(session, sessions, branches);
    const isShown = session.id === shownSession;
    return (
      <li key={session.id} className="ac-agent">
        <button
          type="button"
          className="ws-session"
          aria-current={isShown || undefined}
          aria-label={[session.name, item?.repository, stateName(session), providerLabel(session.provider)].filter(Boolean).join(", ")}
          data-tip={agentTip(session)}
          data-tip-side="right"
          onClick={() => onSession(session)}
        >
          <AgentState session={session} />
          <span className="ws-session-text">
            <span className="ac-name">
              <AgentBrandIcon family={session.family} size={14} />
              <b>{session.name}</b>
              <small data-tip-overflow="">{item?.repository ?? session.worktree}</small>
              <ProviderMark provider={session.provider} />
            </span>
            <AgentAge session={session} />
            <BranchTrail status={ownTrail(session, sessions, branches)} branch={item?.branch ?? session.branch} />
          </span>
        </button>
        {error ? (
          <FilesProblem error={error} />
        ) : (
          <Changes
            files={files}
            omitted={omitted}
            isGuess={isShared}
            isShown={isShown}
            othersOf={(file) => file.sessions.filter((id) => id !== session.id).map(nameOf)}
            onOpen={(path) => onChange(session.worktree, path)}
          />
        )}
      </li>
    );
  };

  return (
    <div className="ws-tree ac-list">
      {list.failure && <FailureNotice title="Chưa liệt kê được worktree" failure={list.failure} />}
      {failure && <FailureNotice title="Chưa đọc được agent" failure={failure} />}
      {!failure && sessions.length === 0 && <p className="ws-none">Chưa có agent</p>}
      {groupByState(sessions).map(({ state, title, sessions: inside }) => (
        <section key={state} aria-label={title}>
          <GroupTitle title={title} total={inside.length} isOpen={!closed.has(state)} onToggle={() => toggle(state)} />
          {!closed.has(state) && <ul>{inside.map(row)}</ul>}
        </section>
      ))}
      {loose.length > 0 && (
        <section aria-label="Không gán agent">
          <GroupTitle
            title="Không gán agent"
            tip="Không có agent nào chạy lúc tệp đổi, hoặc phiên đã đóng"
            total={loose.reduce((sum, { files, omitted }) => sum + files.length + omitted, 0)}
            isOpen={!closed.has(LOOSE)}
            onToggle={() => toggle(LOOSE)}
          />
          {!closed.has(LOOSE) &&
            loose.map(({ worktree, files, omitted }) => (
              <div key={worktree} className="ac-loose">
                <span className="ac-place">
                  <small data-tip-overflow="">{placeOf(worktree)?.repository ?? worktree}</small>
                  <BranchTrail status={undefined} branch={placeOf(worktree)?.branch ?? "HEAD"} />
                </span>
                <Changes files={files} omitted={omitted} othersOf={() => []} onOpen={(path) => onChange(worktree, path)} />
              </div>
            ))}
        </section>
      )}
    </div>
  );
}

export function SidebarLists({ onChange, onReview, reviews, attentionTurn, root, shownPast, onPast, ...tree }: WorktreeTreeProps & Pick<ActivityListProps, "onChange"> & Omit<HistoryListProps, "turn" | "active"> & { onReview: (worktree: string) => void; reviews: Record<string, ReviewProgress>; attentionTurn: number }) {
  const [shown, setShown] = useState<"worktrees" | "agents" | "inbox" | "history">("worktrees");
  const inbox = inboxItems(tree.sessions, tree.branches, reviews);
  useEffect(() => { if (attentionTurn > 0) setShown("inbox"); }, [attentionTurn]);
  const [historyTurn, setHistoryTurn] = useState(0);
  const isWanted = needsAttention(tree.sessions);
  return (
    <>
      <button type="button" className="aw-inbox-toggle" aria-pressed={shown === "inbox"} onClick={() => setShown(shown === "inbox" ? "agents" : "inbox")}>
        <StatusIcon state={inbox.length > 0 ? "waiting" : "idle"} />
        <b>Cần xử lý</b><span>{inbox.length}</span>
      </button>
      <header className="ac-head">
        <SegmentedControl
          label="Xếp theo"
          value={shown === "inbox" ? "agents" : shown}
          onChange={setShown}
          options={[
            { value: "worktrees", label: "Worktree", icon: <WorktreeIcon /> },
            {
              value: "agents",
              label: "Agent",
              icon: (
                <span className="ac-mark" data-wanted={isWanted || undefined} role={isWanted ? "img" : undefined} aria-label={isWanted ? "Có phiên đang chờ hoặc lỗi" : undefined}>
                  <AgentIcon />
                </span>
              ),
            },
            { value: "history", label: "Lịch sử", icon: <ClockIcon /> },
          ]}
        />
        <IconButton label="Đọc lại" disabled={shown !== "history" && tree.list.isBusy} onClick={() => (shown === "history" ? setHistoryTurn((turn) => turn + 1) : tree.list.reload())}>
          <RefreshIcon />
        </IconButton>
      </header>
      {shown === "inbox" ? (
        <div className="ws-tree aw-inbox" aria-label="Cần xử lý" aria-live="polite">
          {tree.failure && <FailureNotice title="Chưa đọc được agent" failure={tree.failure} />}
          {inbox.length === 0 && !tree.failure && <p className="ws-none">Không có việc cần xử lý</p>}
          {inbox.map(({ session, kind }) => (
            <section key={`${kind}:${session.id}`}>
              <b>{kind === "failed" ? "Agent gặp lỗi" : kind === "waiting" ? "Đang chờ bạn" : "Cần review thay đổi"}</b>
              <span>{session.name} · #{session.id}</span>
              <small>{session.worktree}</small>
              <small>{providerLabel(session.provider)}</small>
              {kind === "failed" && <p>{session.error ?? `Mã thoát ${session.exit_code ?? "không rõ"}`}</p>}
              {kind === "review" && <small>Agent đã xong lượt hoặc dừng; chưa xác nhận kiểm tra đạt hoặc bạn đã duyệt diff.</small>}
              <div><Button icon={null} onClick={() => tree.onSession(session as ShownAgent)}>Mở phiên</Button><Button icon={null} onClick={() => {
                const worktree = tree.list.data?.worktrees.find(({ path }) => path === session.worktree);
                if (worktree?.id) onReview(worktree.id);
              }}>Soát diff</Button></div>
            </section>
          ))}
        </div>
      ) : null}
      {shown === "worktrees" && <WorktreeTree {...tree} />}
      {shown === "agents" && <ActivityList {...tree} onChange={onChange} />}
      {shown === "history" && (
        <>
          <HistoryList key={root} active={tree.sessions} root={root} turn={historyTurn} shownPast={shownPast} onPast={onPast} />
          <div className="hs-collapsed">
            <WorktreeTree {...tree} />
          </div>
        </>
      )}
    </>
  );
}
