import { useEffect, useMemo, useRef, useState } from "react";
import { HandoffEvidence } from "./HandoffPanel";
import { recipientState } from "../handoff";
import { takesInput } from "../activity";
import { isRequestShortcut, REQUEST_LIMIT, buildRequestDocument, excerptSource } from "../agentWorkflow";
import type { AgentRequest as Request, ContextAttachment } from "../agentWorkflow";
import { currentContext, keepPicked } from "../contextFreshness";
import type { StaleContext } from "../contextFreshness";
import type { AgentSession, BranchStatus, WorktreeChoice } from "../core";
import { failureReason, readChanges, readFile, toFailure } from "../core";
import { count, sessionNumber } from "../format";
import { AttachIcon, BranchIcon, Button, CheckIcon, CloseIcon, CopyIcon, FolderIcon, IconButton, SegmentedControl, SendIcon, StatusIcon, TooltipLayer } from "../kit";
import { RequestDocument } from "./RequestDocument";
import { HandoffRelay } from "./HandoffRelay";
import { StaleContexts } from "./StaleContexts";
import { AgentChoice } from "./AgentParts";
import { branchName } from "./ReviewContext";
import type { ShownAgent } from "./useAgents";
import { focusTab } from "./focusTab";
import { radioKeys } from "./radioKeys";
import { labels, t } from "../language";

interface AgentRequestProps {
  request: Request;
  tree: WorktreeChoice | undefined;
  status?: BranchStatus;
  sessions: ShownAgent[];
  liveSessions?: AgentSession[];
  onSend: (session: AgentSession, text: string) => Promise<"manual" | "submitted">;
  onClose: () => void;
}

const SEND_LABEL = labels({ ready: "sendRequest", sending: "sending", transferring: "sendingAgentRequest", sent: "sent" });

const readLines = async (file: string) => (await readFile(file)).data.lines;

export function AgentRequest({ request, tree, status: branchStatus, sessions, liveSessions = sessions, onSend, onClose }: AgentRequestProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const task = useRef<HTMLTextAreaElement>(null);
  const busy = useRef(false);
  const delivered = useRef(false);
  const needsEnter = useRef(false);
  const [instruction, setInstruction] = useState(request.instruction);
  const [attachments, setAttachments] = useState(request.attachments);
  const [stale, setStale] = useState<StaleContext[]>([]);
  const [snapshot, setSnapshot] = useState<AgentSession[]>();
  const available = snapshot ?? sessions.filter((session) => session.worktree === request.worktree && takesInput(session));
  const [recipient, setRecipient] = useState<AgentSession | undefined>(() => request.handoff ? undefined : available.find(({ id }) => id === request.recipient) ?? (available.length === 1 ? available[0] : undefined));
  const { selected, unavailable } = recipientState(recipient, available, liveSessions);
  const retained = request.handoff ? unavailable : undefined;
  const [status, setStatus] = useState<keyof typeof SEND_LABEL>("ready");
  const [problem, setProblem] = useState<string>();
  const [copied, setCopied] = useState(false);
  const [view, setView] = useState<"markdown" | "plain">(request.handoff ? "plain" : "markdown");
  const preview = useMemo(() => {
    try { return { ...buildRequestDocument(instruction, attachments, request.worktree), error: undefined }; }
    catch (reason) { return { text: "", task: "", excerpts: [], error: toFailure(reason).error.message }; }
  }, [instruction, attachments, request.worktree]);
  const { text } = preview;
  const isOver = text.length > REQUEST_LIMIT;
  const isLocked = status !== "ready";
  const alert = problem ?? preview.error;
  const transferring = status === "transferring";
  const pending = transferring || status === "sending";
  const removed = request.attachments
    .filter((item) => !attachments.includes(item))
    .map((item) => item.listsFiles ? t("countFileNames", { count: count(item.lines.length) }) : item.label);

  useEffect(() => {
    const previous = document.activeElement;
    const element = dialog.current!;
    element.showModal();
    task.current?.focus();
    return () => {
      element.close();
      const canReturn = !needsEnter.current && previous instanceof HTMLElement && previous !== document.body && previous.isConnected;
      if (canReturn) previous.focus();
      else requestAnimationFrame(() => focusTab(document.querySelector(".fl-root")));
    };
  }, []);

  useEffect(() => {
    if (!isLocked && document.activeElement === document.body) task.current?.focus({ preventScroll: true });
  }, [isLocked, stale, attachments]);

  const treeId = tree?.kind === "folder" ? undefined : tree?.id;
  const readTree = treeId == null ? undefined : async () => (await readChanges(treeId)).data;
  useEffect(() => {
    let isCurrent = true;
    void currentContext(request.attachments, readLines, readTree).then((known) => {
      if (isCurrent) setAttachments((all) => all.map((item) => (item.origin === undefined && known.attachments[request.attachments.indexOf(item)]) || item));
    });
    return () => { isCurrent = false; };
  }, [request.attachments, treeId]);

  const report = (reason: unknown) => setProblem(failureReason(reason));
  const finish = () => {
    if (!selected || delivered.current) return;
    delivered.current = true;
    setStatus("sent");
    request.onSent?.(selected);
    if (request.handoff) onClose();
  };
  const settle = (index: number, attachment: ContextAttachment) => {
    setAttachments((all) => all.with(index, attachment));
    setStale((all) => all.filter((item) => item.index !== index));
    setCopied(false);
  };
  const remove = (index: number) => {
    setAttachments((all) => all.filter((_, at) => at !== index));
    setStale((all) => all.filter((item) => item.index !== index).map((item) => (item.index > index ? { ...item, index: item.index - 1 } : item)));
    setCopied(false);
  };
  const isBlocked = !selected || !instruction.trim() || !!preview.error || isOver || isLocked || stale.length > 0;
  const send = async () => {
    if (busy.current || !selected || isBlocked) return;
    busy.current = true;
    setSnapshot(available);
    setStatus("sending");
    setProblem(undefined);
    try {
      const checked = await currentContext(attachments, readLines, readTree);
      setAttachments(checked.attachments);
      setStale(checked.stale);
      if (checked.stale.length > 0) {
        setSnapshot(undefined);
        setStatus("ready");
        return;
      }
      const result = await onSend(selected, buildRequestDocument(instruction, checked.attachments, request.worktree).text);
      if (result === "manual") {
        needsEnter.current = true;
        onClose();
        return;
      }
    } catch (reason) {
      setSnapshot(undefined);
      setStatus("ready");
      report(reason);
      return;
    } finally {
      busy.current = false;
    }
    if (request.handoff) setStatus("transferring");
    else finish();
  };
  const close = () => {
    if (busy.current) return;
    if (transferring) finish();
    else onClose();
  };
  const copy = () =>
    void navigator.clipboard.writeText(text).then(() => {
      setCopied(true);
      setProblem(undefined);
    }, report);

  const pastes = status === "ready" && selected && !selected.codex_stdio;
  const advice = pastes ? t("verifyTerminalInput") : undefined;

  return (
    <dialog ref={dialog} className="aw-request" aria-labelledby="aw-request-title" onCancel={(event) => { event.preventDefault(); close(); }} onKeyDown={(event) => {
      event.stopPropagation();
      if (!isRequestShortcut(event.nativeEvent)) return;
      event.preventDefault();
      void send();
    }}>
      <header className="ws-bar">
        <h2 id="aw-request-title">{t("assignTask")}</h2>
        <span className="aw-place" data-tip={request.worktree}>
          {tree?.kind === "folder" ? <FolderIcon /> : <BranchIcon />}
          <b>{tree ? branchName(tree) : request.worktree.split("/").at(-1)}</b>
        </span>
        <i />
        <IconButton label={t("close")} disabled={status === "sending"} onClick={close}>
          <CloseIcon />
        </IconButton>
      </header>
      <div className="aw-request-body">
        {available.length === 0 && !retained ? (
          <p className="aw-nobody" role="status">{request.handoff ? t("noEligibleSession") : t("noAgentIsRunning")}</p>
        ) : request.handoff ? (
          <HandoffRelay origin={request.handoff.origin} options={available} unavailable={retained} selected={selected} locked={isLocked} transferring={transferring} onSelect={setRecipient} onFinish={finish} />
        ) : (
          <div className="aw-recipients" role="radiogroup" aria-label={t("assignToAgent")} onKeyDown={radioKeys}>
            {available.map((session) => (
              <div key={session.id} className="ws-new-agent">
                <AgentChoice
                  family={session.family}
                  name={session.name}
                  provider={session.provider}
                  detail={available.some((other) => other !== session && other.name === session.name) ? sessionNumber(session.id) : undefined}
                  isPicked={session === selected}
                  disabled={isLocked}
                  onClick={() => setRecipient(session)}
                />
              </div>
            ))}
          </div>
        )}
        <StaleContexts attachments={attachments} stale={stale} onKeep={(index) => settle(index, keepPicked(attachments[index]!))} onUse={settle} />
        <div className="aw-workbench">
          <section className="aw-compose" aria-label={t("taskAndContext")}>
            <label>
              {t("task")}
              <textarea ref={task} className="aw-instruction" rows={6} value={instruction} disabled={isLocked} onChange={(event) => { setInstruction(event.target.value); setCopied(false); }} />
            </label>
            <div className="aw-context-head"><AttachIcon /><b>{t("context")}</b><small>{count(attachments.length)}</small></div>
            {attachments.length === 0 ? (
              <p className="aw-context-empty">{t("noContextAttached")}</p>
            ) : (
              <ul className="aw-chips" aria-label={t("selectedContext")}>
                {attachments.map((attachment, index) => (
                  <li key={index}>
                    <code data-tip-overflow="">{excerptSource(attachment)}</code>
                    <IconButton label={t("removeSource", { source: excerptSource(attachment) })} disabled={isLocked} onClick={() => remove(index)}>
                      <CloseIcon />
                    </IconButton>
                  </li>
                ))}
              </ul>
            )}
            {request.handoff && <HandoffEvidence snapshot={request.handoff.snapshot} status={tree?.branch === request.handoff.snapshot.document.source.branch ? branchStatus : undefined} />}
            {request.handoff && (
              <p className="aw-omissions">
                <b>{t("notSent")}</b>
                {[t("chatHistory"), "diff", t("fileContents"), t("agentPermissions"), ...request.handoff.omissions, ...removed].join(", ")}
              </p>
            )}
          </section>
          <section className="aw-preview-pane" aria-labelledby="aw-preview-title">
            <div className="aw-preview-head">
              <b id="aw-preview-title">{t("contentToSend")}</b>
              <small className="aw-size" role={isOver ? "alert" : undefined} data-over={isOver || undefined} data-tip={t("upToLimitCharacters", { limit: count(REQUEST_LIMIT) })}>{`${count(text.length)}/${count(REQUEST_LIMIT)}`}</small>
              <SegmentedControl<"markdown" | "plain"> label={t("viewMode")} options={[{ value: "markdown", label: "Markdown" }, { value: "plain", label: t("plainText") }]} value={view} onChange={setView} />
            </div>
            {view === "plain" ? (
              <textarea className="aw-preview" aria-labelledby="aw-preview-title" readOnly rows={12} value={text} />
            ) : (
              <RequestDocument task={preview.task} excerpts={preview.excerpts} />
            )}
          </section>
        </div>
        {alert && (
          <p className="ws-problem" role="alert">
            <StatusIcon state="failed" />
            <span>{alert}</span>
          </p>
        )}
      </div>
      <footer className="ws-panel-foot" aria-live="polite">
        <Button icon={copied ? <CheckIcon /> : <CopyIcon />} disabled={!text || pending} onClick={copy}>{copied ? t("copied") : t("copyRequest")}</Button>
        {(available.length > 0 || retained || isLocked) && (
          <Button variant="primary" aria-keyshortcuts="Control+Enter Meta+Enter" aria-busy={pending} shortcutLabel={pending || status === "sent" ? undefined : "Ctrl/⌘ ↵"} icon={pending ? <StatusIcon state="current" /> : status === "sent" ? <CheckIcon /> : <SendIcon />} disabled={isBlocked} aria-description={advice} data-tip={advice} onClick={() => void send()}>{pastes ? t("pasteInSession") : SEND_LABEL[status]}</Button>
        )}
      </footer>
      <TooltipLayer />
    </dialog>
  );
}
