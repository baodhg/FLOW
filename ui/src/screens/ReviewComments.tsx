import { useEffect, useRef } from "react";
import { Button, CheckIcon, CloseIcon, CommentIcon, EditIcon, IconButton, TrashIcon, UndoIcon } from "../kit";
import { lineName, placeName } from "../review";
import type { ReviewComment } from "../review";
import type { Draft } from "../reviewNotes";

interface DraftCardProps {
  draft: Draft;
  onNote: (note: string) => void;
  onSave: () => void;
  onDiscard: () => void;
}

export function DraftCard({ draft, onNote, onSave, onDiscard }: DraftCardProps) {
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    field.current?.focus({ preventScroll: true });
    field.current?.closest("form")?.scrollIntoView({ block: "nearest" });
  }, [draft.path, draft.side, draft.first, draft.last]);
  return (
    <form
      className="rv-card"
      onSubmit={(event) => {
        event.preventDefault();
        onSave();
      }}
    >
      <textarea
        ref={field}
        rows={3}
        value={draft.note}
        aria-label={`Nhận xét ${placeName(draft)}`}
        placeholder={`Nhận xét dòng ${lineName(draft)}`}
        onChange={(event) => onNote(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
            event.preventDefault();
            onSave();
          } else if (event.key === "Escape") {
            event.preventDefault();
            event.currentTarget.closest<HTMLElement>(".rv-stack")?.focus({ preventScroll: true });
            if (!draft.note.trim()) onDiscard();
          }
        }}
      />
      <div className="rv-card-actions">
        <Button type="submit" variant="primary" icon={<CheckIcon />} shortcutLabel="⌘↵" disabled={!draft.note.trim()}>
          Lưu
        </Button>
        <Button icon={<CloseIcon />} onClick={onDiscard}>
          Huỷ
        </Button>
      </div>
    </form>
  );
}

interface CommentCardProps {
  comment: ReviewComment;
  isStale?: boolean;
  onEdit: (comment: ReviewComment) => void;
  onRemove: (comment: ReviewComment) => void;
}

export function CommentCard({ comment, isStale, onEdit, onRemove }: CommentCardProps) {
  return (
    <article className="rv-card" aria-label={`Nhận xét ${placeName(comment)}`}>
      <header>
        <CommentIcon />
        {isStale ? <code>{placeName(comment)}</code> : <span>dòng {lineName(comment)}</span>}
        {isStale && <span className="rv-warn">Dòng đã đổi</span>}
        <i />
        <IconButton label="Sửa nhận xét" onClick={() => onEdit(comment)}>
          <EditIcon />
        </IconButton>
        <IconButton isDanger label="Xoá nhận xét" onClick={() => onRemove(comment)}>
          <TrashIcon />
        </IconButton>
      </header>
      <p>{comment.note}</p>
    </article>
  );
}

export function RemovedCard({ onRestore }: { onRestore: () => void }) {
  return (
    <div className="rv-card rv-removed" role="status">
      <span>Đã xoá nhận xét</span>
      <Button icon={<UndoIcon />} onClick={onRestore}>
        Hoàn tác
      </Button>
    </div>
  );
}
