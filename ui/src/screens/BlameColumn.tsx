import { useMemo } from "react";
import type { Blame, Commit } from "../core";
import { exactTime, shortAge } from "../format";
import type { DiffMode } from "../kit";
import { HistoryDialog } from "./HistoryDialog";
import { useLocalChanges } from "./useLocalChanges";
import { t } from "../language";


export function BlameMark({ blame, line, onOpen }: { blame: Blame; line: number; onOpen: (commit: Commit) => void }) {
  const at = blame.lines[line - 1] ?? null;
  const starts = line === 1 || (blame.lines[line - 2] ?? null) !== at;
  const commit = at === null ? undefined : blame.commits[at];
  if (!starts) return <span className="ws-blame" />;
  if (!commit) return <span className="ws-blame"><b>{t("uncommitted")}</b></span>;
  const { id, author, authored_at, subject } = commit;
  return (
    <button type="button" className="ws-blame" aria-label={t("openCommitSubject", { subject })} data-tip={`${subject}\n${author}, ${exactTime(authored_at * 1000)}\n${id.slice(0, 7)}`} onClick={() => onOpen({ ...commit, parents: [], refs: [] })}>
      <b>{author}</b><time>{shortAge(authored_at * 1000)}</time>
    </button>
  );
}

export function BlamedHistory({ worktree, path, commit, mode, onMode, onClose }: { worktree: string; path: string; commit: Commit; mode: DiffMode; onMode: (mode: DiffMode) => void; onClose: () => void }) {
  const state = useLocalChanges(worktree, worktree, undefined);
  const start = useMemo(() => ({ path, commit }), [path, commit]);
  return <HistoryDialog state={state} mode={mode} onMode={onMode} onClose={onClose} start={start} />;
}
