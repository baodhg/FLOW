import { useEffect, useMemo, useRef, useState } from "react";
import { HandoffEvidence } from "./HandoffPanel";
import { recipientState } from "../handoff";
import { takesInput } from "../activity";
import { isRequestShortcut, REQUEST_LIMIT, buildRequestDocument } from "../agentWorkflow";
import type { AgentRequest as Request, ContextAttachment } from "../agentWorkflow";
import type { AgentSession, BranchStatus, WorktreeChoice } from "../core";
import { failureReason, toFailure } from "../core";
import { count } from "../format";
import { AttachIcon, BranchIcon, Button, CheckIcon, CloseIcon, CopyIcon, FolderIcon, IconButton, SegmentedControl, SendIcon, StatusIcon, TooltipLayer } from "../kit";
import { RequestDocument } from "./RequestDocument";
import { HandoffRelay } from "./HandoffRelay";
import { AgentChoice } from "./AgentParts";
import { branchName } from "./ReviewContext";
import type { ShownAgent } from "./useAgents";

interface AgentRequestProps {
  request: Request;
  tree: WorktreeChoice | undefined;
  status?: BranchStatus;
  sessions: ShownAgent[];
  liveSessions?: AgentSession[];
  onSend: (session: AgentSession, text: string) => Promise<void>;
  onClose: () => void;
}

const SEND_LABEL = { ready: "Gửi yêu cầu", sending: "Đang gửi…", transferring: "Đang chuyển", sent: "Đã gửi" };

const sourceOf = ({ label, first, lines }: ContextAttachment) => `${label}:${lines.length > 1 ? `${first}-${first + lines.length - 1}` : first}`;

export function AgentRequest({ request, tree, status: branchStatus, sessions, liveSessions = sessions, onSend, onClose }: AgentRequestProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const task = useRef<HTMLTextAreaElement>(null);
  const busy = useRef(false);
  const delivered = useRef(false);
  const [instruction, setInstruction] = useState(request.instruction);
  const [attachments, setAttachments] = useState(request.attachments);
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
    .map((item) => item.label === "Tên tệp" ? `${count(item.lines.length)} tên tệp` : item.label);

  useEffect(() => {
    const previous = document.activeElement;
    const element = dialog.current!;
    element.showModal();
    task.current?.focus();
    return () => {
      element.close();
      if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
    };
  }, []);

  const report = (reason: unknown) => setProblem(failureReason(reason));
  const finish = () => {
    if (!selected || delivered.current) return;
    delivered.current = true;
    setStatus("sent");
    request.onSent?.(selected);
    if (request.handoff) onClose();
  };
  const send = async () => {
    if (busy.current || !selected || !instruction.trim() || preview.error || isOver || isLocked) return;
    busy.current = true;
    setSnapshot(available);
    setStatus("sending");
    setProblem(undefined);
    try {
      await onSend(selected, text);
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

  return (
    <dialog ref={dialog} className="aw-request" aria-labelledby="aw-request-title" onCancel={(event) => { event.preventDefault(); close(); }} onKeyDown={(event) => {
      event.stopPropagation();
      if (!isRequestShortcut(event.nativeEvent)) return;
      event.preventDefault();
      void send();
    }}>
      <header className="ws-bar">
        <h2 id="aw-request-title">Giao việc</h2>
        <span className="aw-place" data-tip={request.worktree}>
          {tree?.kind === "folder" ? <FolderIcon /> : <BranchIcon />}
          <b>{tree ? branchName(tree) : request.worktree.split("/").at(-1)}</b>
        </span>
        <i />
        <IconButton label="Đóng" disabled={status === "sending"} onClick={close}>
          <CloseIcon />
        </IconButton>
      </header>
      <div className="aw-request-body">
        {available.length === 0 && !retained ? (
          <p className="aw-nobody" role="status">{request.handoff ? "Chưa có phiên nhận phù hợp" : "Chưa có agent đang chạy"}</p>
        ) : request.handoff ? (
          <HandoffRelay origin={request.handoff.origin} options={available} unavailable={retained} selected={selected} locked={isLocked} transferring={transferring} onSelect={setRecipient} onFinish={finish} />
        ) : (
          <div className="aw-recipients" role="radiogroup" aria-label="Agent nhận việc">
            {available.map((session) => (
              <div key={session.id} className="ws-new-agent">
                <AgentChoice
                  family={session.family}
                  name={session.name}
                  provider={session.provider}
                  detail={available.some((other) => other !== session && other.name === session.name) ? `#${session.id}` : undefined}
                  isPicked={session === selected}
                  disabled={isLocked}
                  onClick={() => setRecipient(session)}
                />
              </div>
            ))}
          </div>
        )}
        <div className="aw-workbench">
          <section className="aw-compose" aria-label="Nhiệm vụ và ngữ cảnh">
            <label>
              Việc cần làm
              <textarea ref={task} className="aw-instruction" rows={6} value={instruction} disabled={isLocked} onChange={(event) => { setInstruction(event.target.value); setCopied(false); }} />
            </label>
            <div className="aw-context-head"><AttachIcon /><b>Ngữ cảnh</b><small>{count(attachments.length)}</small></div>
            {attachments.length === 0 ? (
              <p className="aw-context-empty">Chưa kèm ngữ cảnh</p>
            ) : (
              <ul className="aw-chips" aria-label="Ngữ cảnh đã chọn">
                {attachments.map((attachment, index) => (
                  <li key={index}>
                    <code data-tip-overflow="">{sourceOf(attachment)}</code>
                    <IconButton label={`Bỏ ${sourceOf(attachment)}`} disabled={isLocked} onClick={() => { setAttachments((all) => all.filter((_, at) => at !== index)); setCopied(false); }}>
                      <CloseIcon />
                    </IconButton>
                  </li>
                ))}
              </ul>
            )}
            {request.handoff && <HandoffEvidence snapshot={request.handoff.snapshot} status={tree?.branch === request.handoff.snapshot.document.source.branch ? branchStatus : undefined} />}
            {request.handoff && (
              <p className="aw-omissions">
                <b>Không gửi</b>
                {["lịch sử chat", "diff", "nội dung tệp", "quyền agent", ...request.handoff.omissions, ...removed].join(", ")}
              </p>
            )}
          </section>
          <section className="aw-preview-pane" aria-labelledby="aw-preview-title">
            <div className="aw-preview-head">
              <b id="aw-preview-title">Nội dung sẽ gửi</b>
              <small className="aw-size" role={isOver ? "alert" : undefined} data-over={isOver || undefined} data-tip={`Tối đa ${count(REQUEST_LIMIT)} ký tự`}>{`${count(text.length)}/${count(REQUEST_LIMIT)}`}</small>
              <SegmentedControl<"markdown" | "plain"> label="Chế độ xem" options={[{ value: "markdown", label: "Markdown" }, { value: "plain", label: "Nguyên văn" }]} value={view} onChange={setView} />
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
        <Button icon={copied ? <CheckIcon /> : <CopyIcon />} disabled={!text || pending} onClick={copy}>{copied ? "Đã chép" : "Chép yêu cầu"}</Button>
        {(available.length > 0 || retained || isLocked) && (
          <Button variant="primary" aria-keyshortcuts="Control+Enter Meta+Enter" aria-busy={pending} shortcutLabel={pending || status === "sent" ? undefined : "Ctrl/⌘ ↵"} icon={pending ? <StatusIcon state="current" /> : status === "sent" ? <CheckIcon /> : <SendIcon />} disabled={!selected || !instruction.trim() || !!preview.error || isOver || isLocked} onClick={() => void send()}>{SEND_LABEL[status]}</Button>
        )}
      </footer>
      <TooltipLayer />
    </dialog>
  );
}
