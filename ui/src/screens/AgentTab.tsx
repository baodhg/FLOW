import { HandoffPanel } from "./HandoffPanel";
import type { HandoffActions } from "./HandoffPanel";
import { useEffect, useRef, useState } from "react";
import { forgetAgentSession, removeAgentWorktree, stopAgentSession, toFailure } from "../core";
import type { BranchStatus } from "../core";
import { count } from "../format";
import { AgentBrandIcon, SwapIcon, Button, CloseIcon, DiffIcon, IconButton, SendIcon, StatusIcon, StopIcon, TerminalIcon, TrashIcon, UndoIcon } from "../kit";
import { commandName, commandText, commandsOf } from "../worktreeCommands";
import { AgentState, AgentTime, BranchTrail, ProviderMark, SessionModel, stateName } from "./AgentParts";
import { AttachSelection } from "./AttachSelection";
import { CommandState } from "./CommandTab";
import { OutputMirror } from "./OutputMirror";
import { TerminalPane } from "./TerminalPane";
import type { TerminalSession } from "./terminalSession";
import { isActive } from "./useAgents";
import type { ShownAgent } from "./useAgents";
import { t } from "../language";
import "./worktree-setup.css";

interface AgentTabProps {
  handoff?: HandoffActions;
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

export function AgentTab({ handoff, session, trail, branch, terminal, setup, isCurrent, onCommand, onChanged, onRemoved, onRequest, onReview }: AgentTabProps) {
  const [isHandingOff, display] = useState(false);
  const handoffButton = useRef<HTMLSpanElement>(null);
  const back = () => {
    display(false);
    requestAnimationFrame(() => handoffButton.current?.querySelector("button")?.focus());
  };
  const [problem, setProblem] = useState<string>();
  const [changedFiles, setChangedFiles] = useState<number>();
  const [archiveFailure, setArchiveFailure] = useState<{ text: string; confirmed: boolean }>();
  const [isRemoving, setRemoving] = useState(false);
  const isRunning = isActive(session);

  useEffect(() => {
    if (isCurrent && !isHandingOff) terminal?.focus();
  }, [terminal, isCurrent, isHandingOff]);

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
        <SessionModel session={session} />
        <BranchTrail status={trail} branch={branch} />
        {commandsOf(session).map((command) => (
          <button key={command.kind} type="button" className="ws-setup-chip" aria-label={t("openKindTerminalCommand", { kind: commandName(command.kind), command: commandText(command) })} data-tip={`${commandName(command.kind)} ${commandText(command)}`} onClick={() => onCommand(command.terminal)}>
            <TerminalIcon />
            {commandName(command.kind)}
            <CommandState command={command} />
          </button>
        ))}
        <i />
        <AgentTime session={session} />
        {handoff && <span ref={handoffButton}><IconButton label={t("handoff")} onClick={() => display(!isHandingOff)}><SwapIcon /></IconButton></span>}
        <IconButton label={t("assignTask")} onClick={() => onRequest()}>
          <SendIcon />
        </IconButton>
        <AttachSelection disabled={!terminal} read={() => terminal?.selectedText() || undefined} onAttach={onRequest} />
        <IconButton label={t("reviewDiff")} onClick={onReview}>
          <DiffIcon />
        </IconButton>
        {isRunning && (
          <Button icon={<StopIcon />} onClick={() => void attempt(() => stopAgentSession(session.id).then(onChanged))}>
            {t("stop")}
          </Button>
        )}
        {!isRunning && !session.owns_worktree && (
          <Button icon={<CloseIcon />} onClick={() => void attempt(() => forgetAgentSession(session.id).then(onChanged))}>
            {t("closeSession")}
          </Button>
        )}
        {!isRunning && session.owns_worktree && changedFiles === undefined && (
          <Button icon={<TrashIcon />} variant="danger" disabled={isRemoving} onClick={() => void remove(false)}>
            {t("deleteWorktree")}
          </Button>
        )}
      </header>
      {changedFiles !== undefined && (
        <div className="ws-confirm" role="alertdialog" aria-label={t("confirmWorktreeDeletion")}>
          <b>{t("deleteTheWorktreeWithCountChanged", { count: count(changedFiles) })}</b>
          <Button icon={<UndoIcon />} autoFocus onClick={() => setChangedFiles(undefined)}>
            {t("keep")}
          </Button>
          <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(true)}>
            {t("delete")}
          </Button>
        </div>
      )}
      {archiveFailure && (
        <div className="ws-confirm ws-archive-failed" role="alertdialog" aria-label={t("archiveCommandFailed")}>
          <pre>{archiveFailure.text}</pre>
          <Button icon={<UndoIcon />} autoFocus onClick={() => setArchiveFailure(undefined)}>
            {t("keep")}
          </Button>
          <Button icon={<TrashIcon />} variant="danger" onClick={() => void remove(archiveFailure.confirmed, true)}>
            {t("deleteAnyway")}
          </Button>
        </div>
      )}
      {(problem ?? session.error) && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem ?? session.error}</span>
        </p>
      )}
      {handoff && isHandingOff ? <HandoffPanel key={handoff.treeId} {...handoff} origin={session} onBack={back} /> : terminal && <TerminalPane session={terminal} isActive isAlone onSelect={nothing} onStartAgain={nothing} />}
      {!terminal && setup && <OutputMirror session={setup} label={t("setupOutput")} />}
    </div>
  );
}
