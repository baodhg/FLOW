import type { DiffReport, OmittedFile } from "./core";
import { isImage } from "./diffKinds.ts";

type Hidden = Pick<OmittedFile, "path" | "reason">;

const TAGS: Record<string, string> = {
  sensitive_path: "secret",
  hidden: "dotfile",
  build_directory: "build",
  lock_or_minified: "lockfile",
  binary: "binary",
  not_text: "non-UTF-8",
  not_a_file: "symlink / repo lồng",
  too_large: "quá lớn",
  size_limit: "diff > 1 MB",
  unreadable: "không đọc được",
  whitespace_only: "whitespace",
};
const TIPS: Record<string, string> = {
  sensitive_path: "có thể chứa secret (.env, key, credential)",
  hidden: "dotfile",
  build_directory: "nằm trong thư mục build",
  lock_or_minified: "lockfile, sinh tự động",
  binary: "tệp binary",
  not_text: "không phải UTF-8",
  not_a_file: "symlink hoặc repo lồng",
  too_large: "tệp quá lớn",
  size_limit: "tổng diff vượt 1 MB",
  unreadable: "không đọc được tệp",
  whitespace_only: "chỉ đổi whitespace",
};

const isMinified = ({ path, reason }: Hidden) => reason === "lock_or_minified" && path.toLowerCase().split("/").at(-1)!.includes(".min.");

const LOADABLE = ["hidden", "build_directory", "lock_or_minified", "size_limit", "too_large"];
const reasonOf = (item: Hidden) => (isMinified(item) ? "minified, sinh tự động" : (TIPS[item.reason] ?? item.reason));

export const isLoadable = (item: Hidden) => LOADABLE.includes(item.reason) && !isImage(item);
export const unreadTip = (item: Hidden) => `Diff ẩn: ${reasonOf(item)}`;
export const omittedTag = (item: Hidden) => (isImage(item) ? "ảnh" : isMinified(item) ? "minified" : (TAGS[item.reason] ?? item.reason));
export const omittedTip = (item: Hidden) => isImage(item) ? "Bấm để xem ảnh trước và sau" : isLoadable(item) ? `Load diff: ${reasonOf(item)}` : unreadTip(item);

export function withLoaded(report: DiffReport, reads: Map<string, DiffReport>): DiffReport {
  const loaded = report.omitted.flatMap(({ path }) => reads.get(path) ?? []);
  return {
    ...report,
    files: [...report.files, ...loaded.flatMap(({ files }) => files)],
    omitted: report.omitted.flatMap((item) => {
      const read = reads.get(item.path);
      if (!read || read.files.length + read.omitted.length === 0) return [item];
      return read.omitted.map(({ reason }) => ({ ...item, reason }));
    }),
    redacted_lines: loaded.reduce((sum, read) => sum + read.redacted_lines, report.redacted_lines),
    truncated: report.truncated || loaded.some(({ truncated }) => truncated),
  };
}
