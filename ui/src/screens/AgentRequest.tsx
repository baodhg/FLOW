import { useEffect, useMemo, useRef, useState } from "react";
import { providerLabel } from "../agentText";
import { takesInput } from "../activity";
import { requestPreview } from "../agentWorkflow";
import type { AgentRequest as Request } from "../agentWorkflow";
import type { AgentSession } from "../core";
import { toFailure } from "../core";
import { Button, CheckIcon, CopyIcon, SendIcon } from "../kit";

interface AgentRequestProps {
  request: Request;
  sessions: AgentSession[];
  onSend: (session: AgentSession, text: string) => Promise<void>;
  onClose: () => void;
}

export function AgentRequest({ request, sessions, onSend, onClose }: AgentRequestProps) {
  const dialog = useRef<HTMLDialogElement>(null);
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

  useEffect(() => {
    const previous = document.activeElement;
    const element = dialog.current!;
    element.showModal();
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
    if (busy.current || !selected || !instruction.trim() || preview.error || status === "sent") return;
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

  return (
    <dialog ref={dialog} className="aw-request" aria-labelledby="aw-request-title" onCancel={(event) => { event.preventDefault(); if (!busy.current) onClose(); }} onKeyDown={(event) => event.stopPropagation()}>
      <header className="ws-bar"><h2 id="aw-request-title">Giao việc cho agent</h2><i /><Button icon={null} disabled={status === "sending"} onClick={onClose}>{status === "sent" ? "Đóng" : "Huỷ"}</Button></header>
      <div className="aw-request-body">
        <p className="aw-source">Worktree: <code>{request.worktree}</code></p>
        <label>Agent nhận việc
          <select value={selected?.id ?? ""} disabled={status !== "ready"} onChange={(event) => setRecipient(available.find(({ id }) => id === Number(event.target.value)))}>
            <option value="">Chọn agent</option>
            {available.map((session) => <option key={session.id} value={session.id}>{session.name} · #{session.id} · {session.branch}</option>)}
          </select>
        </label>
        {selected && <p className="aw-provider">{providerLabel(selected.provider)}. Agent có thể đọc các tệp khác theo quyền của phiên.</p>}
        {available.length === 0 && <p role="status">Worktree này chưa có agent đang chạy. Có thể giữ nội dung bằng nút Chép yêu cầu rồi tạo phiên agent.</p>}
        <label>Việc cần làm<textarea autoFocus rows={4} value={instruction} disabled={status !== "ready"} onChange={(event) => { setInstruction(event.target.value); setCopied(false); }} /></label>
        {attachments.length > 0 && <section aria-label="Ngữ cảnh đã chọn"><b>Ngữ cảnh đã chọn · {attachments.length}</b><ul>{attachments.map((attachment, index) => <li key={index}><code>{attachment.label}:{attachment.first}</code><Button icon={null} disabled={status !== "ready"} onClick={() => { setAttachments((all) => all.filter((_, at) => at !== index)); setCopied(false); }}>Bỏ</Button></li>)}</ul></section>}
        <label>Nội dung sẽ gửi · {text.length.toLocaleString("vi-VN")} ký tự<textarea className="aw-preview" readOnly rows={10} value={text} /></label>
        {text.length > 65536 && <p role="alert">Yêu cầu vượt 65.536 ký tự. Hãy bớt nội dung trước khi gửi.</p>}
        <p className="aw-source">Chỉ ngữ cảnh bạn chọn được kèm vào yêu cầu. Nội dung này chỉ giữ trong bộ nhớ của cửa sổ.</p>
        {problem && <p className="ws-problem" role="alert">{problem}</p>}
        {preview.error && <p className="ws-problem" role="alert">{preview.error}</p>}
        {status === "sent" && <p role="status">Đã gửi vào terminal của {selected?.name ?? recipient?.name}. Chưa có xác nhận agent hoàn thành hoặc kiểm tra đạt.</p>}
      </div>
      <footer className="ws-panel-foot">
        <Button icon={copied ? <CheckIcon /> : <CopyIcon />} disabled={!text || status === "sending"} onClick={() => void navigator.clipboard.writeText(text).then(() => { setCopied(true); setProblem(undefined); }, report)}>{copied ? "Đã chép" : "Chép yêu cầu"}</Button>
        <Button variant="primary" icon={<SendIcon />} disabled={!selected || !instruction.trim() || !!preview.error || text.length > 65536 || status !== "ready"} onClick={() => void send()}>{status === "sending" ? "Đang gửi…" : status === "sent" ? "Đã gửi" : "Gửi yêu cầu"}</Button>
      </footer>
    </dialog>
  );
}
