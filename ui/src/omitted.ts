import type { OmittedFile } from "./core";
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

export const omittedTag = (item: Hidden) => (isImage(item) ? "ảnh" : isMinified(item) ? "minified" : (TAGS[item.reason] ?? item.reason));
export const omittedTip = (item: Hidden) => isImage(item) ? "Bấm để xem ảnh trước và sau" : `Diff ẩn: ${isMinified(item) ? "minified, sinh tự động" : (TIPS[item.reason] ?? item.reason)}`;
