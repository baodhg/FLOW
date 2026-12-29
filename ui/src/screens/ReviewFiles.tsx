import { useState } from "react";
import type { ReactNode } from "react";
import type { DiffFile, DiffReport, OmittedFile } from "../core";
import type { BranchGroups, ListedBranch } from "../branchTrail";
import { imagesOf } from "../diffKinds";
import { count } from "../format";
import { omittedTag, omittedTip } from "../omitted";
import { BranchIcon, ChevronDownIcon, CommentIcon, FileIcon } from "../kit";
import type { ReviewFile } from "./reviewFile";
import { t } from "../language";

export const truncatedTip = () => t("filesNotShownAreUnderHidden");
const STATUS = {
  added: { letter: "A", get name() { return t("added"); } },
  modified: { letter: "M", get name() { return t("modified"); } },
  deleted: { letter: "D", get name() { return t("deleted"); } },
  renamed: { letter: "R", get name() { return t("renamed"); } },
  untracked: { letter: "U", get name() { return t("untracked"); } },
} as const;

export function StatusLetter({ file }: { file: Pick<DiffFile, "status" | "old_path"> }) {
  const { letter, name } = STATUS[file.status];
  const full = file.old_path ? t("nameFromOld", { name, old: file.old_path }) : name;
  return (
    <span className="rv-letter" data-status={file.status} data-tip={full} aria-label={full} role="img">
      {letter}
    </span>
  );
}

export function OmittedMark({ item }: { item: OmittedFile }) {
  return <>
    <small className="rv-tag" data-secret={item.reason === "sensitive_path" || undefined} data-tip={omittedTip(item)}>{omittedTag(item)}</small>
    <LineCounts added={item.added ?? 0} removed={item.removed ?? 0} />
    {item.status && <StatusLetter file={{ status: item.status, old_path: null }} />}
  </>;
}

export function LineCounts({ added, removed }: { added: number; removed: number }) {
  return (
    <span className="rv-counts">
      {added > 0 && <i className="rv-added">+{count(added)}</i>}
      {removed > 0 && <i className="rv-deleted">−{count(removed)}</i>}
    </span>
  );
}

export function PathName({ path }: { path: string }) {
  const slash = path.lastIndexOf("/");
  return (
    <>
      <b data-tip-overflow="">{path.slice(slash + 1)}</b>
      <span className="rv-folder" data-tip-overflow=""><bdi dir="ltr">{path.slice(0, Math.max(0, slash))}</bdi></span>
    </>
  );
}

function BranchList({ label, branches, branch, onBranch }: { label: string; branches: ListedBranch[]; branch: string | undefined; onBranch: (name: string) => void }) {
  if (branches.length === 0) return null;
  return (
    <ul aria-label={label}>
      {branches.map(({ name, isNew }) => (
        <li key={name}>
          <button type="button" className="rv-file rv-branch" aria-current={name === branch || undefined} onClick={() => onBranch(name)}>
            <BranchIcon />
            <b data-tip-overflow="">{name}</b>
            <small>{isNew ? t("new") : t("changed")}</small>
          </button>
        </li>
      ))}
    </ul>
  );
}

interface ReviewFilesProps {
  lead?: ReactNode;
  isTruncated: boolean;
  base: string;
  branches: BranchGroups;
  branch: string | undefined;
  onBranch: (name: string) => void;
  files: ReviewFile[];
  omitted: DiffReport["omitted"];
  waiting: DiffReport["omitted"];
  current: string | undefined;
  notedCount: (path: string) => number;
  onOpen: (path: string) => void;
}

export function ReviewFiles({ lead, isTruncated, base, branches, branch, onBranch, files, omitted, waiting, current, notedCount, onOpen }: ReviewFilesProps) {
  const [showsBranches, setShowsBranches] = useState(true);
  const [showsOthers, setShowsOthers] = useState(false);
  const [showsFiles, setShowsFiles] = useState(true);
  const [showsOmitted, setShowsOmitted] = useState(false);
  const extras = [...imagesOf({ omitted }), ...waiting];
  const unseen = omitted.filter((item) => !extras.includes(item));
  const total = files.length + extras.length;
  return (
    <div className="rv-files">
      {lead}
      {branches.passed.length + branches.others.length > 0 && (
        <section>
          <button type="button" className="rv-group" aria-expanded={showsBranches} onClick={() => setShowsBranches(!showsBranches)}>
            <ChevronDownIcon />
            <b>{t("branches")}</b>
            <em>{count(branches.passed.length)}</em>
          </button>
          {showsBranches && (
            <>
              <BranchList label={t("branchesThisWorktreeHasBeenOn")} branches={branches.passed} branch={branch} onBranch={onBranch} />
              {branches.others.length > 0 && (
                <button type="button" className="rv-group rv-others" aria-expanded={showsOthers} data-tip={t("newOrChangedBranchesThisWorktree")} onClick={() => setShowsOthers(!showsOthers)}>
                  <ChevronDownIcon />
                  <b>{t("other")}</b>
                  <em>{count(branches.others.length)}</em>
                </button>
              )}
              {showsOthers && <BranchList label={t("otherNewOrChangedBranches")} branches={branches.others} branch={branch} onBranch={onBranch} />}
            </>
          )}
        </section>
      )}
      {total > 0 && lead && (
        <button type="button" className="rv-group" aria-expanded={showsFiles} onClick={() => setShowsFiles(!showsFiles)}>
          <ChevronDownIcon />
          <b data-tip-overflow="">{t("comparedWithBase", { base })}</b>
          {isTruncated && <span className="rv-warn" data-tip={truncatedTip()}>{t("cutAt1Mb")}</span>}
          <LineCounts added={files.reduce((sum, { added }) => sum + added, 0)} removed={files.reduce((sum, { removed }) => sum + removed, 0)} />
          <em>{count(total)}</em>
        </button>
      )}
      {total > 0 && (showsFiles || !lead) && (
        <ul aria-label={t("changedFiles")}>
          {files.map(({ file, added, removed }) => {
            const noted = notedCount(file.path);
            return (
              <li key={file.path}>
                <button type="button" className="rv-file" aria-current={file.path === current || undefined} onClick={() => onOpen(file.path)}>
                  <FileIcon path={file.path} status={file.status} />
                  <PathName path={file.path} />
                  {noted > 0 && <em data-tip={t("countComments", { count: noted })}><CommentIcon />{noted}</em>}
                  <LineCounts added={added} removed={removed} />
                  <StatusLetter file={file} />
                </button>
              </li>
            );
          })}
          {extras.map((item) => (
            <li key={item.path}>
              <button type="button" className="rv-file" onClick={() => onOpen(item.path)}>
                <FileIcon path={item.path} status={item.status} />
                <PathName path={item.path} />
                <OmittedMark item={item} />
              </button>
            </li>
          ))}
        </ul>
      )}
      {unseen.length > 0 && (
        <section>
          <button type="button" className="rv-group" aria-expanded={showsOmitted} onClick={() => setShowsOmitted(!showsOmitted)}>
            <ChevronDownIcon />
            <b>{t("hiddenReviewFiles")}</b>
            <em>{count(unseen.length)}</em>
          </button>
          {showsOmitted && (
            <ul aria-label={t("filesNotShown")}>
              {unseen.map((item) => (
                <li key={item.path} className="rv-omitted">
                  <FileIcon path={item.path} status={item.status} />
                  <PathName path={item.path} />
                  <OmittedMark item={item} />
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
