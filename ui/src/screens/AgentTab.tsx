import { useEffect, useState } from "react";
import { providerLabel } from "../agentText";
import { forgetAgentSession, removeAgentWorktree, stopAgentSession, toFailure } from "../core";
import type { WorktreeChoice } from "../core";
import { count } from "../format";
import { Button, CloseIcon, StatusIcon, StopIcon, TrashIcon, UndoIcon } from "../kit";
import { AgentState, AgentTime, BranchTrail, stateName } from "./AgentParts";
import { TerminalPane } from "./TerminalPane";
import type { TerminalSession } from "./terminalSession";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";
import { branchTrail } from "./worktrees";

interface AgentTabProps {
  session: ShownAgent;
  worktree: WorktreeChoice | undefined;
  terminal: TerminalSession;
  isCurrent: boolean;
  onChanged: () => Promise<void>;
  onRemoved: () => Promise<void>;
}

const nothing = () => undefined;

export function AgentTab({ session, worktree, terminal, isCurrent, onChanged, onRemoved }: AgentTabProps) {
  const [problem, setProblem] = useState<string>();
  const [changedFiles, setChangedFiles] = useState<number>();
  const isRunning = isActive(session);

  useEffect(() => {
    if (isCurrent) terminal.focus();
  }, [terminal, isCurrent]);

  const attempt = async (request: () => Promise<unknown>) => {
    try {
      await request();
      setProblem(undefined);
    } catch (reason) {
      const { message, causes } = toFailure(reason).error;
      const pending = /^worktree has (\d+) changed files; confirmation is required$/.exec(message)?.[1];
      if (pending) setChangedFiles(Number(pending));
      else setProblem([message, ...causes].join(": "));
    }
  };
  const remove = (confirmed: boolean) =>
    attempt(async () => {
      await removeAgentWorktree(session.id, confirmed);
      await onRemoved();
    });

  return (
    <div className="ws-agent">
      <header className="ws-bar">
        <span data-tip={stateName(session)} role="img" aria-label={stateName(session)}>
          <AgentState session={session} />
        </span>
        <span className="ws-provider">{providerLabel(session.provider)}</span>
        <BranchTrail branches={branchTrail(session, worktree)} />
        <i />
        <AgentTime session={session} />
        {isRunning && (
          <Button icon={<StopIcon />} onClick={() => void attempt(() => stopAgentSession(session.id).then(onChanged))}>
            Dừng
          </Button>
        )}
        {!isRunning && !session.owns_worktree && (
          <Button icon={<CloseIcon />} onClick={() => void attempt(() => forgetAgentSession(session.id).then(onChanged))}>
            Đóng phiên
          </Button>
        )}
        {!isRunning && session.owns_worktree && changedFiles === undefined && (
          <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(false)}>
            Xoá worktree
          </Button>
        )}
      </header>
      {changedFiles !== undefined && (
        <div className="ws-confirm" role="alertdialog" aria-label="Xác nhận xoá worktree">
          <b>Xoá worktree cùng {count(changedFiles)} tệp thay đổi?</b>
          <Button icon={<UndoIcon />} autoFocus onClick={() => setChangedFiles(undefined)}>
            Giữ lại
          </Button>
          <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(true)}>
            Xoá
          </Button>
        </div>
      )}
      {(problem ?? session.error) && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem ?? session.error}</span>
        </p>
      )}
      <TerminalPane session={terminal} isActive isAlone onSelect={nothing} onStartAgain={nothing} />
    </div>
  );
}
