import { useEffect, useRef, useState } from "react";
import type { AgentRequest } from "../agentWorkflow";
import { failureReason, listHandoffs, readHandoff } from "../core";
import type { AgentSession, BranchStatus, WorktreeChoice } from "../core";
import { handoffDraft, handoffRoute, handoffEvidence } from "../handoff";
import type { HandoffRead } from "../handoff";
import { AgentBrandIcon, BranchIcon, Button, CloseIcon, FileIcon, IconButton, RefreshIcon, SendIcon, SwapIcon, WorktreeIcon } from "../kit";
import "./handoff-panel.css";

export interface HandoffActions {
  treeId: string;
  status?: BranchStatus;
  choices: WorktreeChoice[];
  refreshTrees: () => void;
  onOpen: (tree: string) => void;
  onCompose: (draft: AgentRequest) => void;
}

interface Props extends HandoffActions {
  origin: AgentSession;
  onBack: () => void;
}

const status = { in_progress: "Đang làm", done: "Đã xong", blocked: "Đang vướng" };

const comparison = { same: "Cùng commit", different: "Khác commit", unknown: "Chưa đối chiếu" };

export function HandoffEvidence({ snapshot, status }: { snapshot: HandoffRead; status?: BranchStatus }) {
  const { source, verification } = snapshot.document;
  const evidence = handoffEvidence(snapshot, status);
  const issue = status && status.worktree === snapshot.target ? status.files_error ?? status.error : undefined;
  return (
    <section className="ho-evidence" aria-label="Đối chiếu commit">
      <div><b>HEAD đã ghi nhận</b><code data-tip={evidence.head}>{evidence.head?.slice(0, 8) ?? "Chưa xác định"}</code></div>
      <div>
        <span>Nguồn <code data-tip={source.commit}>{source.commit === "unknown" ? "Chưa rõ commit" : source.commit.slice(0, 8)}</code></span>
        <b data-match={evidence.source}>{comparison[evidence.source]}</b>
      </div>
      {issue && <span role="alert">{[issue.message, ...issue.causes].join(": ")}</span>}
      {source.state === "dirty" && <strong>Nguồn có thay đổi chưa commit</strong>}
      {source.state === "unknown" && <span>Chưa rõ trạng thái nguồn</span>}
      {evidence.dirty && <strong>Worktree có thay đổi chưa commit</strong>}
      {verification.length > 0 && (
        <>
          <span>Agent báo, Desk chưa chạy lại</span>
          {verification.map(({ check, result, reference }, index) => (
            <details key={index}>
              <summary><span>{check} — {result}</span> <b data-match={evidence.checks[index]}>{comparison[evidence.checks[index]!]}</b></summary>
              <code>{reference}</code>
            </details>
          ))}
        </>
      )}
    </section>
  );
}

function Checkpoint({ origin, treeId, choices, status: branchStatus, onOpen, onCompose, snapshot }: HandoffActions & { origin: AgentSession; snapshot: HandoffRead }) {
  const [receipt, setReceipt] = useState<AgentSession>();
  const record = snapshot.document;
  const { task, source } = record;
  const route = handoffRoute(origin, snapshot, choices);
  if (!route.allowed) {
    const open = route.open;
    return (
      <div className="ho-block">
        <b>Nhánh hoặc worktree không khớp</b>
        <code>{route.currentBranch ?? "Chưa rõ nhánh hiện tại"} → {source.branch}</code>
        {open !== undefined ? <Button icon={<WorktreeIcon />} onClick={() => onOpen(open)}>Mở đúng worktree</Button> :
          <span>{!route.currentBranch ? "Không xác định được nhánh đang checkout" :
            route.currentBranch !== source.branch ? "Worktree hiện tại đang ở nhánh khác" :
            snapshot.target ? "Cần mở lại phiên trên nhánh đã lưu" : "Không xác định được worktree phù hợp trong phạm vi Desk"}</span>}
      </div>
    );
  }
  const rows: [string, string[]][] = [
    ["Mục tiêu", [task.goal]], ["Đã xong", record.completed], ["Đang dở", record.in_progress], ["Còn lại", record.pending],
    ["Tiếp theo", [record.next]], ["Đã chốt", record.decisions], ["Ràng buộc", record.constraints],
    ["Chưa rõ", record.unknowns], ["Đã bỏ qua", record.omissions],
  ];
  const compose = () => {
    setReceipt(undefined);
    onCompose({ ...handoffDraft(origin, treeId, snapshot), onSent: setReceipt });
  };
  return (
    <>
      <div className="ho-body">
        <h3>{task.id}</h3>
        <div className="ho-meta">
          <BranchIcon />{source.branch}
          <span>{source.agent}</span><span>{status[task.status]}</span>
        </div>
        <HandoffEvidence snapshot={snapshot} status={branchStatus} />
        <dl>
          {rows.filter(([, lines]) => lines.length > 0).map(([label, lines]) => (
            <div key={label}><dt>{label}</dt><dd>{lines.join("\n")}</dd></div>
          ))}
        </dl>
        {record.attempts.length > 0 && <details><summary>Đã thử {record.attempts.length} cách</summary><p>{record.attempts.join("\n")}</p></details>}
        <div className="ho-files">{record.files.map((name, index) => <code key={index}><FileIcon />{name}</code>)}</div>
      </div>
      <footer>
        {receipt && <span role="status">Đã gửi <AgentBrandIcon family={receipt.family} /><b>{receipt.name} #{receipt.id}</b>{receipt.provider}</span>}
        <Button variant="primary" icon={<SendIcon />} onClick={compose}>Giao việc</Button>
      </footer>
    </>
  );
}

export function HandoffPanel(props: Props) {
  const { treeId, onBack, refreshTrees } = props;
  const title = useRef<HTMLHeadingElement>(null);
  const [turn, refresh] = useState(0);
  const [tasks, setTasks] = useState<[string, string][]>();
  const [task, select] = useState<string>();
  const [snapshot, show] = useState<HandoffRead>();
  const [problem, fail] = useState<string>();
  useEffect(() => title.current?.focus(), []);
  useEffect(() => {
    let active = true;
    refreshTrees();
    void listHandoffs(treeId).then((items) => {
      if (!active) return;
      setTasks(items);
      select((prior) => items.some(([id]) => id === prior) ? prior : items[0]?.[0]);
    }, (error) => { if (active) fail(failureReason(error)); });
    return () => { active = false; };
  }, [treeId, turn, refreshTrees]);
  useEffect(() => {
    if (!task || !tasks) return;
    let active = true;
    void readHandoff(treeId, task).then((record) => {
      if (active) show(record);
    }, (error) => { if (active) fail(failureReason(error)); });
    return () => { active = false; };
  }, [treeId, task, tasks]);
  const clear = () => {
    show(undefined);
    fail(undefined);
  };
  return (
    <section className="ho-panel" aria-label="Bàn giao" onKeyDown={(event) => {
      if (event.key === "Escape" && !(event.target instanceof HTMLSelectElement)) {
        event.stopPropagation();
        onBack();
      }
    }}>
      <div className="ho-head">
        <SwapIcon /><h2 tabIndex={-1} ref={title}>Bàn giao</h2>
        {tasks && tasks.length > 1 && (
          <select className="fl-field" aria-label="Nhiệm vụ" value={task} onChange={(event) => { clear(); select(event.target.value); }}>
            {tasks.map(([id]) => <option key={id} value={id}>{id}</option>)}
          </select>
        )}
        <IconButton label="Đọc lại bàn giao" onClick={() => { clear(); setTasks(undefined); refresh((value) => value + 1); }}><RefreshIcon /></IconButton>
        <IconButton label="Về phiên" onClick={onBack}><CloseIcon /></IconButton>
      </div>
      {problem ? <p role="alert">{problem}</p> : !tasks?.length ? <p role="status">{tasks ? "Chưa có bản bàn giao" : "Đang đọc…"}</p> :
        snapshot ? <Checkpoint {...props} snapshot={snapshot} /> : <p role="status">Đang đọc…</p>}
    </section>
  );
}
