import { useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import type { DiffFile, OpenedFolder, WorktreeChoice } from "../core";
import { count } from "../format";
import { Button, ChevronDownIcon, CommentIcon, DiffView, EmptyState, EyeOffIcon, FileIcon, IconButton, Kbd, Pane, RefreshIcon, SplitPane } from "../kit";
import type { DiffRow, DiffSelection, SplitLayout } from "../kit";
import { REDACTED, anchorOf, changeBlocks, isStale, linesOf, placeName, placeOf, quoteOf, requestText } from "../review";
import type { LineRange, ReviewComment, ReviewLine, SendReviewRequest } from "../review";
import { FailureNotice } from "./FailureNotice";
import { CommentCard, CommentDock, DraftCard } from "./ReviewComments";
import { useDiff, useWorktrees } from "./useReview";
import { removeComment, restoreComment, saveDraft } from "./useReviewNotes";
import type { ReviewSession } from "./useReviewNotes";
import { useStepKeys } from "./useStepKeys";
import { WorktreePicker, branchName } from "./WorktreePicker";

const OMITTED_LABELS: Record<string, string> = {
  sensitive_path: "Tên tệp giống tệp chứa bí mật",
  hidden: "Tệp hoặc thư mục ẩn",
  build_directory: "Thư mục kết quả build",
  lock_or_minified: "Tệp khoá phiên bản hoặc đã nén",
  binary: "Tệp nhị phân",
  not_text: "Không phải văn bản UTF-8",
  not_a_file: "Liên kết hoặc repo lồng bên trong",
  too_large: "Tệp mới quá lớn",
  size_limit: "Diff vượt giới hạn kích thước",
  unreadable: "Không đọc được",
};
const KINDS = { "+": "added", "-": "removed", " ": "context" } as const;

const toRow = (line: ReviewLine): DiffRow => ({
  kind: KINDS[line.kind],
  hunk: line.hunk,
  oldNumber: line.old_line ?? undefined,
  newNumber: line.new_line ?? undefined,
  text: line.text === REDACTED ? null : line.text,
});

const countKind = (file: DiffFile, kind: string) => file.hunks.reduce((sum, hunk) => sum + hunk.lines.filter((line) => line.kind === kind).length, 0);
const stateOf = (file: DiffFile) => {
  const header = file.hunks[0]?.header;
  if (header?.startsWith("@@ -0,0 ")) return "Mới";
  return header?.includes(" +0,0 ") ? "Đã xoá" : undefined;
};

function firstChoice(worktrees: WorktreeChoice[]): string | undefined {
  const open = worktrees.filter((item) => item.id !== null);
  const linked = open.filter((item) => item.branch !== item.base_branch);
  const wanted = open.find((item) => item.id === ".") ?? linked.find((item) => item.changed + item.untracked > 0) ?? linked[0] ?? open[0];
  return wanted?.id ?? undefined;
}

function PathName({ path }: { path: string }) {
  const slash = path.lastIndexOf("/");
  return (
    <>
      <b data-tip-overflow="">{path.slice(slash + 1)}</b>
      <span data-tip-overflow=""><bdi dir="ltr">{path.slice(0, slash + 1)}</bdi></span>
    </>
  );
}

interface ReviewPageProps {
  folder: OpenedFolder;
  session: ReviewSession;
  split: SplitLayout;
  onSplit: (layout: SplitLayout) => void;
  onSend?: SendReviewRequest;
}

export function ReviewPage({ folder, session, split, onSplit, onSend }: ReviewPageProps) {
  const list = useWorktrees();
  const choices = list.data?.worktrees ?? [];
  const kept = choices.some((item) => item.id !== null && item.id === session.worktree) ? session.worktree : undefined;
  const worktree = kept ?? firstChoice(choices);
  const choice = choices.find((item) => item.id !== null && item.id === worktree);
  const diff = useDiff(worktree);
  const report = diff.data;
  const [path, setPath] = useState<string>();
  const [selection, setSelection] = useState<DiffSelection>();

  const files = useMemo(() => (report?.files ?? []).map((file) => ({ file, lines: linesOf(file), added: countKind(file, "+"), removed: countKind(file, "-") })), [report]);
  const changes = useMemo(() => files.flatMap(({ lines }, at) => changeBlocks(lines).map((block) => ({ ...block, at }))), [files]);
  const at = Math.max(0, files.findIndex((item) => item.file.path === path));
  const active = files[at];
  const headers = useMemo(() => (active?.file.hunks ?? []).map((hunk) => hunk.header), [active]);
  const rows = useMemo(() => (active?.lines ?? []).map(toRow), [active]);
  const range: LineRange | undefined = selection && { first: Math.min(selection.anchor, selection.head), last: Math.max(selection.anchor, selection.head) };

  const notes = session.notesOf(worktree ?? "");
  const update = (change: Parameters<ReviewSession["update"]>[1]) => session.update(worktree ?? "", change);
  const { comments, draft } = notes;

  const open = useCallback((file: string, block: LineRange | undefined) => {
    setPath(file);
    setSelection(block && { anchor: block.last, head: block.first });
  }, []);

  useEffect(() => {
    const still = files.find((item) => item.file.path === path) ?? files[0];
    if (still) open(still.file.path, changeBlocks(still.lines)[0]);
  }, [files]);

  const position = changes.reduce((found, change, index) => (change.at < at || (change.at === at && range !== undefined && change.first <= range.first) ? index : found), -1);
  const step = (delta: number) => {
    if (changes.length === 0) return;
    const isInside = position >= 0 && changes[position]!.at === at && range?.first === changes[position]!.first;
    const next = delta > 0 ? position + 1 : isInside ? position - 1 : position;
    const change = changes[(next + changes.length) % changes.length]!;
    open(files[change.at]!.file.path, change);
  };
  useStepKeys(step);

  const inFile = changes.filter((change) => change.at === at);
  const here = position >= 0 && changes[position]!.at === at ? inFile.indexOf(changes[position]!) + 1 : 0;

  const startDraft = () => {
    if (!active || !range) return;
    const place = { path: active.file.path, ...placeOf(active.lines, range.first, range.last), quote: quoteOf(active.lines, range.first, range.last) };
    update((all) => {
      const isEditing = all.draft?.id !== undefined;
      return { ...(isEditing ? saveDraft(all) : all), draft: { ...place, note: isEditing ? "" : (all.draft?.note ?? "") } };
    });
  };
  const edit = (comment: ReviewComment) => update((all) => ({ ...saveDraft(all), draft: comment }));
  const remove = (comment: ReviewComment) => update((all) => removeComment(all, comment.id));
  const goTo = (comment: ReviewComment) => {
    const target = files.find((item) => item.file.path === comment.path);
    if (!target) return;
    const last = anchorOf(comment, target.lines);
    open(comment.path, last === undefined ? changeBlocks(target.lines)[0] : { first: last - comment.quote.length + 1, last });
  };

  const placed = useMemo(() => {
    const found = new Map<number, ReviewComment[]>();
    for (const comment of comments) {
      if (!active || comment.path !== active.file.path || comment.id === draft?.id) continue;
      const row = anchorOf(comment, active.lines);
      if (row !== undefined) found.set(row, [...(found.get(row) ?? []), comment]);
    }
    return found;
  }, [comments, active, draft?.id]);
  const draftRow = active && draft?.path === active.file.path ? (anchorOf({ ...draft, id: 0 }, active.lines) ?? active.lines.length - 1) : undefined;
  const cards = new Map(
    [...new Set([...placed.keys(), ...(draftRow === undefined ? [] : [draftRow])])].map((row): [number, ReactNode] => [
      row,
      <div key="cards" className="rv-inline">
        {placed.get(row)?.map((comment) => <CommentCard key={comment.id} comment={comment} onEdit={edit} onRemove={remove} />)}
        {row === draftRow && draft && (
          <DraftCard
            draft={draft}
            onNote={(note) => update((all) => (all.draft ? { ...all, draft: { ...all.draft, note } } : all))}
            onSave={() => update(saveDraft)}
            onDiscard={() => update((all) => ({ ...all, draft: undefined }))}
          />
        )}
      </div>,
    ]),
  );
  const staleIds = useMemo(() => new Set(comments.filter((comment) => isStale(comment, report?.files ?? [])).map((comment) => comment.id)), [comments, report]);

  const base = report?.base_branch ?? choice?.base_branch ?? "main";
  const branch = choice ? branchName(choice) : "";
  const isMain = choice !== undefined && choice.branch !== null && choice.branch === choice.base_branch;
  const request = { worktree: worktree ?? "", text: requestText({ branch, base, comments, files: report?.files ?? [] }) };
  const reload = () => {
    list.reload();
    diff.reload();
  };

  if (list.failure) {
    return (
      <section className="overview app-start">
        <FailureNotice title="Chưa liệt kê được worktree" failure={list.failure}>
          <Button icon={<RefreshIcon />} onClick={list.reload}>
            Đọc lại
          </Button>
        </FailureNotice>
      </section>
    );
  }
  if (!list.data) return <section className="overview app-start"><p className="pane-note" role="status">Đang đọc worktree trong {folder.name}.</p></section>;
  if (choices.length === 0) {
    return (
      <section className="overview app-start">
        <EmptyState title="Chưa có repo git nào ở đây">Mở một thư mục có repo git thì thay đổi của từng worktree hiện ở màn này.</EmptyState>
        {list.data.unreadable.map((repo) => (
          <p key={repo.path} className="cs-warn">Không đọc được <code>{repo.path}</code>: <span lang="en">{repo.reason}</span></p>
        ))}
        <Button icon={<RefreshIcon />} onClick={list.reload}>
          Đọc lại
        </Button>
      </section>
    );
  }

  return (
    <SplitPane
      layout={split}
      onLayoutChange={onSplit}
      separatorLabel="Độ rộng hai cột"
      primary={
        <Pane title="Thay đổi" swapLabel="Đảo hai cột">
          <div className="cs-head">
            <WorktreePicker choices={choices} current={choice} onChoose={session.onWorktree} />
            <div className="cs-status">
              <p className="cs-summary" role="status">
                {!worktree
                  ? "Không có worktree nào nằm trong thư mục đang mở."
                  : diff.isBusy
                    ? "Đang đọc diff."
                    : report
                      ? isMain
                        ? `Phần chưa commit trên ${base}.`
                        : `So với chỗ tách khỏi ${base}, gồm cả phần chưa commit.`
                      : "Chưa đọc được diff."}
              </p>
              <Button icon={<RefreshIcon />} onClick={reload} disabled={diff.isBusy}>
                Đọc lại
              </Button>
            </div>
            {list.data.unreadable.length > 0 && (
              <p className="cs-warn" data-tip={list.data.unreadable.map((repo) => `${repo.path}: ${repo.reason}`).join("\n")}>
                Có {count(list.data.unreadable.length)} repo không đọc được.
              </p>
            )}
            {report?.truncated && <p className="cs-warn">Diff vượt giới hạn 1 MB nên bị cắt. Tệp chưa hiện nằm ở phần Không hiện; tệp cuối trong danh sách có thể thiếu dòng.</p>}
            {report && (
              <dl className="cs-facts">
                <div><dt>Tệp đổi</dt><dd>{count(files.length)}</dd></div>
                <div><dt>Không hiện</dt><dd>{count(report.omitted.length)}</dd></div>
                <div><dt>Dòng bị che</dt><dd>{count(report.redacted_lines)}</dd></div>
              </dl>
            )}
          </div>
          <div className="cs-results rv-files">
            {files.length > 0 && (
              <ul aria-label="Tệp thay đổi">
                {files.map(({ file, lines, added, removed }, index) => {
                  const noted = comments.filter((comment) => comment.path === file.path).length;
                  return (
                    <li key={file.path}>
                      <button type="button" className="rv-file" aria-current={index === at || undefined} onClick={() => open(file.path, changeBlocks(lines)[0])}>
                        <FileIcon />
                        <PathName path={file.path} />
                        {stateOf(file) && <small>{stateOf(file)}</small>}
                        {noted > 0 && <em data-tip={`${noted} nhận xét`}><CommentIcon />{noted}</em>}
                        <i className="rv-added">+{count(added)}</i>
                        <i className="rv-removed-count">−{count(removed)}</i>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
            {report && report.omitted.length > 0 && (
              <section aria-label="Tệp không hiện">
                <h3>Không hiện</h3>
                <ul>
                  {report.omitted.map((item) => (
                    <li key={item.path} className="rv-omitted">
                      <EyeOffIcon />
                      <PathName path={item.path} />
                      <small>{OMITTED_LABELS[item.reason] ?? item.reason}</small>
                    </li>
                  ))}
                </ul>
              </section>
            )}
          </div>
          {(comments.length > 0 || notes.removed) && (
            <CommentDock
              comments={comments}
              staleIds={staleIds}
              removed={notes.removed}
              request={request}
              onGoTo={goTo}
              onRemove={remove}
              onRestore={() => update(restoreComment)}
              onSend={onSend}
            />
          )}
        </Pane>
      }
      secondary={
        <Pane title={active ? active.file.path : "Diff"} isPath={Boolean(active)} subtitle={active ? `${count(active.added)} dòng thêm, ${count(active.removed)} dòng xoá` : undefined} swapLabel="Đảo hai cột">
          {diff.failure && (
            <FailureNotice title="Chưa đọc được diff" failure={diff.failure}>
              <Button icon={<RefreshIcon />} onClick={reload}>
                Đọc lại
              </Button>
            </FailureNotice>
          )}
          {!worktree && <EmptyState title="Chưa có gì để soát">Worktree nằm ngoài thư mục đang mở. Mở thư mục chứa worktree đó để soát.</EmptyState>}
          {report && !active && (
            <EmptyState title={report.omitted.length > 0 ? "Không có tệp nào hiện được" : `Chưa có thay đổi so với ${base}`}>
              {report.omitted.length > 0 ? "Mọi tệp đã đổi nằm ở phần Không hiện, kèm lý do." : "Khi nhánh này có thay đổi, bấm Đọc lại để thấy từng dòng ở đây."}
            </EmptyState>
          )}
          {active && (
            <>
              <div className="cs-nav">
                <span role="status">
                  Thay đổi <b>{here}</b> trong <b>{inFile.length}</b> của tệp này
                </span>
                <span className="cs-total">
                  {count(position + 1)} / {count(changes.length)} toàn bộ
                </span>
                <IconButton label="Thay đổi trước" shortcut="⇧⌘G" className="cs-prev" onClick={() => step(-1)}>
                  <ChevronDownIcon />
                </IconButton>
                <IconButton label="Thay đổi sau" shortcut="⌘G" onClick={() => step(1)}>
                  <ChevronDownIcon />
                </IconButton>
                <Kbd>⌘G</Kbd>
                <Button icon={<CommentIcon />} shortcutLabel="↵" disabled={!range} onClick={startDraft}>
                  Nhận xét
                </Button>
              </div>
              {draft && draft.path !== active.file.path && (
                <p className="cs-warn cs-moved">Nhận xét đang viết dở ở {placeName(draft)}. Bấm Nhận xét để chuyển nó tới dòng đang chọn.</p>
              )}
              {rows.length === 0 ? (
                <p className="pane-note">Không có dòng nào đổi: tệp rỗng hoặc chỉ đổi quyền.</p>
              ) : (
                <DiffView
                  key={active.file.path}
                  label={`Diff của ${active.file.path}`}
                  rows={rows}
                  headers={headers}
                  redactedLabel="Dòng này bị che vì giống bí mật"
                  selection={selection}
                  onSelect={setSelection}
                  onOpen={startDraft}
                  scrollKey={split.flipped}
                  cards={cards}
                />
              )}
            </>
          )}
        </Pane>
      }
    />
  );
}
