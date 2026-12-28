import { useState } from "react";
import type { ReactNode } from "react";
import type { DiffFile, DiffReport } from "../core";
import type { BranchGroups, ListedBranch } from "../branchTrail";
import { imagesOf, isImage } from "../diffKinds";
import { count } from "../format";
import { BranchIcon, ChevronDownIcon, CommentIcon, FileIcon } from "../kit";
import type { ReviewFile } from "./reviewFile";

export const OMITTED_LABELS: Record<string, string> = {
  sensitive_path: "Giống tệp bí mật",
  hidden: "Tệp ẩn",
  build_directory: "Kết quả build",
  lock_or_minified: "Tệp khoá hoặc đã nén",
  binary: "Nhị phân",
  not_text: "Không phải UTF-8",
  not_a_file: "Liên kết hoặc repo lồng",
  too_large: "Quá lớn",
  size_limit: "Diff quá 1 MB",
  unreadable: "Không đọc được",
  whitespace_only: "Chỉ đổi khoảng trắng",
};
export const omittedLabel = (item: DiffReport["omitted"][number]) => (isImage(item) ? "Ảnh" : (OMITTED_LABELS[item.reason] ?? item.reason));
export const TRUNCATED_TIP = "Tệp chưa hiện nằm trong Không hiện, tệp cuối có thể thiếu dòng";
const STATUS = {
  added: { letter: "A", name: "Đã thêm" },
  modified: { letter: "M", name: "Đã sửa" },
  deleted: { letter: "D", name: "Đã xoá" },
  renamed: { letter: "R", name: "Đổi tên" },
  untracked: { letter: "U", name: "Chưa theo dõi" },
} as const;

export function StatusLetter({ file }: { file: Pick<DiffFile, "status" | "old_path"> }) {
  const { letter, name } = STATUS[file.status];
  const full = file.old_path ? `${name} từ ${file.old_path}` : name;
  return (
    <span className="rv-letter" data-status={file.status} data-tip={full} aria-label={full} role="img">
      {letter}
    </span>
  );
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
            <small>{isNew ? "Mới" : "Đã đổi"}</small>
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
  current: string | undefined;
  notedCount: (path: string) => number;
  onOpen: (path: string) => void;
}

export function ReviewFiles({ lead, isTruncated, base, branches, branch, onBranch, files, omitted, current, notedCount, onOpen }: ReviewFilesProps) {
  const [showsBranches, setShowsBranches] = useState(true);
  const [showsOthers, setShowsOthers] = useState(false);
  const [showsFiles, setShowsFiles] = useState(true);
  const [showsOmitted, setShowsOmitted] = useState(false);
  const images = imagesOf({ omitted });
  const unseen = omitted.filter((item) => !images.includes(item));
  const total = files.length + images.length;
  return (
    <div className="rv-files">
      {lead}
      {branches.passed.length + branches.others.length > 0 && (
        <section>
          <button type="button" className="rv-group" aria-expanded={showsBranches} onClick={() => setShowsBranches(!showsBranches)}>
            <ChevronDownIcon />
            <b>Nhánh</b>
            <em>{count(branches.passed.length)}</em>
          </button>
          {showsBranches && (
            <>
              <BranchList label="Nhánh cây này đã đi qua" branches={branches.passed} branch={branch} onBranch={onBranch} />
              {branches.others.length > 0 && (
                <button type="button" className="rv-group rv-others" aria-expanded={showsOthers} data-tip="Nhánh mới hoặc đã đổi mà cây này chưa đi qua" onClick={() => setShowsOthers(!showsOthers)}>
                  <ChevronDownIcon />
                  <b>Khác</b>
                  <em>{count(branches.others.length)}</em>
                </button>
              )}
              {showsOthers && <BranchList label="Nhánh khác mới hoặc đã đổi" branches={branches.others} branch={branch} onBranch={onBranch} />}
            </>
          )}
        </section>
      )}
      {total > 0 && lead && (
        <button type="button" className="rv-group" aria-expanded={showsFiles} onClick={() => setShowsFiles(!showsFiles)}>
          <ChevronDownIcon />
          <b>So với {base}</b>
          {isTruncated && <span className="rv-warn" data-tip={TRUNCATED_TIP}>Đã cắt ở 1 MB</span>}
          <LineCounts added={files.reduce((sum, { added }) => sum + added, 0)} removed={files.reduce((sum, { removed }) => sum + removed, 0)} />
          <em>{count(total)}</em>
        </button>
      )}
      {total > 0 && (showsFiles || !lead) && (
        <ul aria-label="Tệp thay đổi">
          {files.map(({ file, added, removed }) => {
            const noted = notedCount(file.path);
            return (
              <li key={file.path}>
                <button type="button" className="rv-file" aria-current={file.path === current || undefined} onClick={() => onOpen(file.path)}>
                  <FileIcon />
                  <PathName path={file.path} />
                  {noted > 0 && <em data-tip={`${noted} nhận xét`}><CommentIcon />{noted}</em>}
                  <LineCounts added={added} removed={removed} />
                  <StatusLetter file={file} />
                </button>
              </li>
            );
          })}
          {images.map((item) => (
            <li key={item.path}>
              <button type="button" className="rv-file" onClick={() => onOpen(item.path)}>
                <FileIcon />
                <PathName path={item.path} />
                <small>{omittedLabel(item)}</small>
              </button>
            </li>
          ))}
        </ul>
      )}
      {unseen.length > 0 && (
        <section>
          <button type="button" className="rv-group" aria-expanded={showsOmitted} onClick={() => setShowsOmitted(!showsOmitted)}>
            <ChevronDownIcon />
            <b>Không hiện</b>
            <em>{count(unseen.length)}</em>
          </button>
          {showsOmitted && (
            <ul aria-label="Tệp không hiện">
              {unseen.map((item) => (
                <li key={item.path} className="rv-omitted">
                  <PathName path={item.path} />
                  <small>{omittedLabel(item)}</small>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </div>
  );
}
