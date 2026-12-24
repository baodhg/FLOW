import { useEffect, useRef, useState } from "react";
import { Button, CheckIcon, CloseIcon, CommentIcon, CopyIcon, EditIcon, IconButton, SendIcon, TrashIcon, UndoIcon } from "../kit";
import { placeName } from "../review";
import type { ReviewComment, ReviewRequest, SendReviewRequest } from "../review";
import { count } from "../format";
import type { Draft } from "./useReviewNotes";

interface DraftCardProps {
  draft: Draft;
  onNote: (note: string) => void;
  onSave: () => void;
  onDiscard: () => void;
}

export function DraftCard({ draft, onNote, onSave, onDiscard }: DraftCardProps) {
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    field.current?.focus();
    field.current?.scrollIntoView({ block: "nearest" });
  }, [draft.path, draft.side, draft.first, draft.last]);
  return (
    <form
      className="rv-card"
      onSubmit={(event) => {
        event.preventDefault();
        onSave();
      }}
    >
      <label>
        <span>Nhận xét cho <code>{placeName(draft)}</code></span>
        <textarea
          ref={field}
          rows={3}
          value={draft.note}
          placeholder="Cần sửa gì ở đoạn này"
          onChange={(event) => onNote(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
              event.preventDefault();
              onSave();
            } else if (event.key === "Escape") {
              event.preventDefault();
              if (draft.note.trim()) event.currentTarget.closest<HTMLElement>(".fl-diff")?.focus({ preventScroll: true });
              else onDiscard();
            }
          }}
        />
      </label>
      <div className="rv-card-actions">
        <Button type="submit" variant="primary" icon={<CheckIcon />} shortcutLabel="⌘↵" disabled={!draft.note.trim()}>
          Lưu nhận xét
        </Button>
        <Button icon={<CloseIcon />} onClick={onDiscard}>
          Bỏ
        </Button>
      </div>
    </form>
  );
}

interface CommentActions {
  onEdit: (comment: ReviewComment) => void;
  onRemove: (comment: ReviewComment) => void;
}

export function CommentCard({ comment, onEdit, onRemove }: CommentActions & { comment: ReviewComment }) {
  return (
    <article className="rv-card">
      <header>
        <CommentIcon />
        <code>{placeName(comment)}</code>
        <IconButton label="Sửa nhận xét" onClick={() => onEdit(comment)}>
          <EditIcon />
        </IconButton>
        <IconButton label="Xoá nhận xét" onClick={() => onRemove(comment)}>
          <TrashIcon />
        </IconButton>
      </header>
      <p>{comment.note}</p>
    </article>
  );
}

interface CommentDockProps {
  comments: ReviewComment[];
  staleIds: Set<number>;
  removed: ReviewComment | undefined;
  request: ReviewRequest;
  onGoTo: (comment: ReviewComment) => void;
  onRemove: (comment: ReviewComment) => void;
  onRestore: () => void;
  onSend: SendReviewRequest | undefined;
}

type Delivery = "idle" | "copied" | "sent" | "failed";
const RESET_MS = 2000;

export function CommentDock({ comments, staleIds, removed, request, onGoTo, onRemove, onRestore, onSend }: CommentDockProps) {
  const [delivery, setDelivery] = useState<Delivery>("idle");
  const [isOpen, setOpen] = useState(false);
  const preview = useRef<HTMLPreElement>(null);
  useEffect(() => {
    if (delivery === "idle" || delivery === "failed") return;
    const timer = window.setTimeout(() => setDelivery("idle"), RESET_MS);
    return () => clearTimeout(timer);
  }, [delivery]);
  useEffect(() => {
    if (delivery === "failed" && preview.current) getSelection()?.selectAllChildren(preview.current);
  }, [delivery]);

  const deliver = async (run: () => Promise<void>, done: Delivery) => {
    try {
      await run();
      setDelivery(done);
    } catch {
      setOpen(true);
      setDelivery("failed");
    }
  };

  return (
    <section className="rv-dock" aria-label="Nhận xét">
      <h3>
        Nhận xét <em>{count(comments.length)}</em>
      </h3>
      {removed && (
        <p className="rv-removed" role="status">
          <span>Đã xoá một nhận xét.</span>
          <Button icon={<UndoIcon />} onClick={onRestore}>
            Hoàn tác
          </Button>
        </p>
      )}
      <ul>
        {comments.map((comment) => (
          <li key={comment.id}>
            <button type="button" onClick={() => onGoTo(comment)}>
              <code data-tip-overflow="">{placeName(comment)}</code>
              <span data-tip-overflow="">{comment.note}</span>
              {staleIds.has(comment.id) && <small className="cs-warn">Dòng này đã đổi sau khi ghi</small>}
            </button>
            <IconButton label="Xoá nhận xét" onClick={() => onRemove(comment)}>
              <TrashIcon />
            </IconButton>
          </li>
        ))}
      </ul>
      {comments.length > 0 && (
        <>
          <details open={isOpen} onToggle={(event) => setOpen(event.currentTarget.open)}>
            <summary>Xem yêu cầu</summary>
            <pre ref={preview} tabIndex={0}>{request.text}</pre>
          </details>
          <div className="rv-card-actions">
            {onSend && (
              <Button variant="primary" icon={<SendIcon />} onClick={() => void deliver(() => onSend(request), "sent")}>
                {delivery === "sent" ? "Đã gửi" : "Gửi cho agent"}
              </Button>
            )}
            <Button variant={onSend ? "secondary" : "primary"} icon={delivery === "copied" ? <CheckIcon /> : <CopyIcon />} onClick={() => void deliver(() => navigator.clipboard.writeText(request.text), "copied")}>
              <span aria-live="polite">{delivery === "copied" ? "Đã chép" : "Chép yêu cầu"}</span>
            </Button>
          </div>
          {delivery === "failed" && <p className="cs-warn" role="alert">Chưa chuyển được yêu cầu. Nội dung đã được chọn sẵn, bấm ⌘C để chép.</p>}
        </>
      )}
    </section>
  );
}
