import { useEffect, useRef } from "react";
import { Button, CheckIcon, CloseIcon, CommentIcon, EditIcon, IconButton, TrashIcon, UndoIcon } from "../kit";
import { lineName, placeName } from "../review";
import type { ReviewComment } from "../review";
import type { Draft } from "../reviewNotes";
import { t } from "../language";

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
        aria-label={t("commentOnPlace", { place: placeName(draft) })}
        placeholder={t("commentOnLineLine", { line: lineName(draft) })}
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
          {t("save")}
        </Button>
        <Button icon={<CloseIcon />} onClick={onDiscard}>
          {t("cancel")}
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
    <article className="rv-card" aria-label={t("commentOnPlace", { place: placeName(comment) })}>
      <header>
        <CommentIcon />
        {isStale ? <code>{placeName(comment)}</code> : <span>{t("lineLineReviewComments", { line: lineName(comment) })}</span>}
        {isStale && <span className="rv-warn">{t("lineChanged")}</span>}
        <i />
        <IconButton label={t("editComment")} onClick={() => onEdit(comment)}>
          <EditIcon />
        </IconButton>
        <IconButton isDanger label={t("deleteComment")} onClick={() => onRemove(comment)}>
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
      <span>{t("commentDeleted")}</span>
      <Button icon={<UndoIcon />} onClick={onRestore}>
        {t("undo")}
      </Button>
    </div>
  );
}
