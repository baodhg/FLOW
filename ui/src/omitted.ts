import type { DiffReport, OmittedFile } from "./core";
import { isImage } from "./diffKinds.ts";
import { t } from "./language.ts";

type Hidden = Pick<OmittedFile, "path" | "reason">;

const TAGS: Record<string, string> = {
  sensitive_path: "secret",
  hidden: "dotfile",
  build_directory: "build",
  lock_or_minified: "lockfile",
  binary: "binary",
  not_text: "non-UTF-8",
  get not_a_file() { return t("symlinkNestedRepo"); },
  get too_large() { return t("tooLarge"); },
  size_limit: "diff > 1 MB",
  get unreadable() { return t("unreadableFolderChanges"); },
  whitespace_only: "whitespace",
};
const TIPS: Record<string, string> = {
  get sensitive_path() { return t("mayContainSecretsEnvKeyCredential"); },
  hidden: "dotfile",
  get build_directory() { return t("insideABuildDirectory"); },
  get lock_or_minified() { return t("lockfileGenerated"); },
  get binary() { return t("binaryFile"); },
  get not_text() { return t("notUtf8"); },
  get not_a_file() { return t("symlinkOrNestedRepo"); },
  get too_large() { return t("fileTooLarge"); },
  get size_limit() { return t("totalDiffExceeds1Mb"); },
  get unreadable() { return t("fileIsUnreadable"); },
  get whitespace_only() { return t("whitespaceChangesOnly"); },
};

const isMinified = ({ path, reason }: Hidden) => reason === "lock_or_minified" && path.toLowerCase().split("/").at(-1)!.includes(".min.");

const LOADABLE = ["hidden", "build_directory", "lock_or_minified", "size_limit", "too_large"];
const reasonOf = (item: Hidden) => (isMinified(item) ? t("minifiedGenerated") : (TIPS[item.reason] ?? item.reason));

export const isLoadable = (item: Hidden) => LOADABLE.includes(item.reason) && !isImage(item);
export const unreadTip = (item: Hidden) => t("diffHiddenReason", { reason: reasonOf(item) });
export const omittedTag = (item: Hidden) => (isImage(item) ? t("image") : isMinified(item) ? "minified" : (TAGS[item.reason] ?? item.reason));
export const omittedTip = (item: Hidden) => isImage(item) ? t("clickToViewTheImageBefore") : isLoadable(item) ? `Load diff: ${reasonOf(item)}` : unreadTip(item);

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
