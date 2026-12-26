import { useEffect, useMemo, useRef, useState } from "react";
import { takesInput } from "../activity";
import { REQUEST_LIMIT, requestPreview } from "../agentWorkflow";
import type { AgentRequest as Request, ContextAttachment } from "../agentWorkflow";
import type { AgentSession, WorktreeChoice } from "../core";
import { toFailure } from "../core";
import { count } from "../format";
import { BranchIcon, Button, CheckIcon, CloseIcon, CopyIcon, FolderIcon, IconButton, SendIcon, StatusIcon, TooltipLayer } from "../kit";
import { AgentChoice } from "./AgentParts";
import { branchName } from "./ReviewContext";
import type { ShownAgent } from "./useAgents";

interface AgentRequestProps {
  request: Request;
  tree: WorktreeChoice | undefined;
  sessions: ShownAgent[];
  onSend: (session: AgentSession, text: string) => Promise<void>;
  onClose: () => void;
}

const SEND_LABEL = { ready: "Gửi yêu cầu", sending: "Đang gửi…", sent: "Đã gửi" };

const sourceOf = ({ label, first, lines }: ContextAttachment) => `${label}:${lines.length > 1 ? `${first}-${first + lines.length - 1}` : first}`;

export function AgentRequest({ request, tree, sessions, onSend, onClose }: AgentRequestProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const task = useRef<HTMLTextAreaElement>(null);
  const busy = useRef(false);
  const [instruction, setInstruction] = useState(request.instruction);
  const [attachments, setAttachments] = useState(request.attachments);
  const available = sessions.filter((session) => session.worktree === request.worktree && takesInput(session));
  const [recipient, setRecipient] = useState<AgentSession | undefined>(() => available.length === 1 ? available[0] : undefined);
  const selected = available.find((session) => session.id === recipient?.id && session.name === recipient.name && session.provider === recipient.provider && session.branch === recipient.branch);
  const [status, setStatus] = useState<"ready" | "sending" | "sent">("ready");
  const [problem, setProblem] = useState<string>();
  const [copied, setCopied] = useState(false);
  const preview = useMemo(() => {
    try { return { text: requestPreview(instruction, attachments, request.worktree), error: undefined }; }
    catch (reason) { return { text: "", error: toFailure(reason).error.message }; }
  }, [instruction, attachments, request.worktree]);
  const { text } = preview;
  const isOver = text.length > REQUEST_LIMIT;
  const isLocked = status !== "ready";
  const alert = problem ?? preview.error;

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

  const report = (reason: unknown) => {
    const { message, causes } = toFailure(reason).error;
    setProblem([message, ...causes].join(": "));
  };
  const send = async () => {
    if (busy.current || !selected || !instruction.trim() || preview.error || isOver || status === "sent") return;
    busy.current = true;
    setStatus("sending");
    setProblem(undefined);
    try {
      await onSend(selected, text);
      setStatus("sent");
      request.onSent?.(selected);
    } catch (reason) {
      setStatus("ready");
      report(reason);
    } finally {
      busy.current = false;
    }
  };
  const copy = () =>
    void navigator.clipboard.writeText(text).then(() => {
      setCopied(true);
      setProblem(undefined);
    }, report);

  return (
    <dialog ref={dialog} className="aw-request" aria-labelledby="aw-request-title" onCancel={(event) => { event.preventDefault(); if (!busy.current) onClose(); }} onKeyDown={(event) => event.stopPropagation()}>
      <header className="ws-bar">
        <h2 id="aw-request-title">Giao việc</h2>
        <span className="aw-place" data-tip={request.worktree}>
          {tree?.kind === "folder" ? <FolderIcon /> : <BranchIcon />}
          <b>{tree ? branchName(tree) : request.worktree.split("/").at(-1)}</b>
        </span>
        <i />
        <IconButton label="Đóng" disabled={status === "sending"} onClick={onClose}>
          <CloseIcon />
        </IconButton>
      </header>
      <div className="aw-request-body">
        {available.length === 0 ? (
          <p className="aw-nobody" role="status">Chưa có agent đang chạy</p>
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
        <label>
          Việc cần làm
          <textarea ref={task} rows={4} value={instruction} disabled={isLocked} onChange={(event) => { setInstruction(event.target.value); setCopied(false); }} />
        </label>
        {attachments.length > 0 && (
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
        <label>
          <span className="aw-preview-head">
            Nội dung sẽ gửi
            <small className="aw-size" role={isOver ? "alert" : undefined} data-over={isOver || undefined} data-tip={`Tối đa ${count(REQUEST_LIMIT)} ký tự`}>{`${count(text.length)}/${count(REQUEST_LIMIT)}`}</small>
          </span>
          <textarea className="aw-preview" readOnly rows={9} value={text} />
        </label>
        {alert && (
          <p className="ws-problem" role="alert">
            <StatusIcon state="failed" />
            <span>{alert}</span>
          </p>
        )}
      </div>
      <footer className="ws-panel-foot" aria-live="polite">
        <Button icon={copied ? <CheckIcon /> : <CopyIcon />} disabled={!text || status === "sending"} onClick={copy}>{copied ? "Đã chép" : "Chép yêu cầu"}</Button>
        {(available.length > 0 || isLocked) && (
          <Button variant="primary" icon={status === "sent" ? <CheckIcon /> : <SendIcon />} disabled={!selected || !instruction.trim() || !!preview.error || isOver || isLocked} onClick={() => void send()}>{SEND_LABEL[status]}</Button>
        )}
      </footer>
      <TooltipLayer />
    </dialog>
  );
}
