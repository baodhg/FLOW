import { useEffect, useState } from "react";
import { forgetAgentSession, removeAgentWorktree, stopAgentSession, toFailure } from "../core";
import type { BranchStatus } from "../core";
import { count } from "../format";
import { AgentBrandIcon, Button, CloseIcon, StatusIcon, StopIcon, TerminalIcon, TrashIcon, UndoIcon } from "../kit";
import { commandName, commandText, commandsOf } from "../worktreeCommands";
import { AgentState, AgentTime, BranchTrail, ProviderMark, stateName } from "./AgentParts";
import { CommandState } from "./CommandTab";
import { OutputMirror } from "./OutputMirror";
import { TerminalPane } from "./TerminalPane";
import type { TerminalSession } from "./terminalSession";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";
import "./worktree-setup.css";

interface AgentTabProps {
  session: ShownAgent;
  trail: BranchStatus | undefined;
  branch: string;
  terminal: TerminalSession | undefined;
  setup: TerminalSession | undefined;
  isCurrent: boolean;
  onCommand: (terminal: number) => void;
  onChanged: () => Promise<void>;
  onRemoved: () => Promise<void>;
  onRequest: (text?: string) => void;
  onReview: () => void;
}

const nothing = () => undefined;

export function AgentTab({ session, trail, branch, terminal, setup, isCurrent, onCommand, onChanged, onRemoved, onRequest, onReview }: AgentTabProps) {
  const [problem, setProblem] = useState<string>();
  const [changedFiles, setChangedFiles] = useState<number>();
  const [archiveFailure, setArchiveFailure] = useState<{ text: string; confirmed: boolean }>();
  const [isRemoving, setRemoving] = useState(false);
  const isRunning = isActive(session);

  useEffect(() => {
    if (isCurrent) terminal?.focus();
  }, [terminal, isCurrent]);

  const attempt = async (request: () => Promise<unknown>, confirmed = false) => {
    try {
      await request();
      setProblem(undefined);
    } catch (reason) {
      const { message, causes } = toFailure(reason).error;
      const pending = /^worktree has (\d+) changed files; confirmation is required$/.exec(message)?.[1];
      if (pending) setChangedFiles(Number(pending));
      else if (message.startsWith("worktree archive failed")) setArchiveFailure({ text: [message, ...causes].join(": "), confirmed });
      else setProblem([message, ...causes].join(": "));
    }
  };
  const remove = (confirmed: boolean, archiveFailedConfirmed = false) =>
    attempt(async () => {
      setRemoving(true);
      setChangedFiles(undefined);
      setArchiveFailure(undefined);
      try {
        await removeAgentWorktree(session.id, confirmed, archiveFailedConfirmed);
      } finally {
        setRemoving(false);
      }
      await onRemoved();
    }, confirmed);

  return (
    <div className="ws-agent">
      <header className="ws-bar">
        <span data-tip={stateName(session)} role="img" aria-label={stateName(session)}>
          <AgentState session={session} />
        </span>
        <AgentBrandIcon family={session.family} size={16} />
        <ProviderMark provider={session.provider} />
        <BranchTrail status={trail} branch={branch} />
        {commandsOf(session).map((command) => (
          <button key={command.kind} type="button" className="ws-setup-chip" aria-label={`Mở terminal ${commandName(command.kind)}, ${commandText(command)}`} data-tip={`${commandName(command.kind)} ${commandText(command)}`} onClick={() => onCommand(command.terminal)}>
            <TerminalIcon />
            {commandName(command.kind)}
            <CommandState command={command} />
          </button>
        ))}
        <i />
        <AgentTime session={session} />
        <Button icon={null} onClick={() => onRequest()}>Giao việc</Button>
        <Button icon={null} disabled={!terminal} onMouseDown={(event) => event.preventDefault()} onClick={() => {
          const text = terminal?.selectedText();
          if (text) onRequest(text);
          else setProblem("Hãy chọn đoạn đầu ra trong terminal trước khi kèm ngữ cảnh.");
        }}>Kèm đoạn terminal</Button>
        <Button icon={null} onClick={onReview}>Soát diff</Button>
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
          <Button icon={<TrashIcon />} variant="danger" disabled={isRemoving} onClick={() => void remove(false)}>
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
      {archiveFailure && (
        <div className="ws-confirm ws-archive-failed" role="alertdialog" aria-label="Lệnh archive lỗi">
          <pre>{archiveFailure.text}</pre>
          <Button icon={<UndoIcon />} autoFocus onClick={() => setArchiveFailure(undefined)}>
            Giữ lại
          </Button>
          <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(archiveFailure.confirmed, true)}>
            Xoá tiếp
          </Button>
        </div>
      )}
      {(problem ?? session.error) && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem ?? session.error}</span>
        </p>
      )}
      {terminal && <TerminalPane session={terminal} isActive isAlone onSelect={nothing} onStartAgain={nothing} />}
      {!terminal && setup && <OutputMirror session={setup} label="Đầu ra setup" />}
    </div>
  );
}
