import { t } from "../language.ts";

export const SKIP_LABELS: Record<string, string> = {
  get ignored() { return t("excludedByGitignore"); },
  get nested_repository() { return t("nestedRepoOrWorktree"); },
  get not_regular() { return t("symlinkOrSpecialFile"); },
  get secret_path() { return t("mayContainSecrets"); },
  hidden: "Dotfile",
  get build_directory() { return t("buildDirectorySkipLabels"); },
  get lock_or_minified() { return t("lockfileOrMinifiedSkipLabels"); },
  get too_large() { return t("fileTooLargeSkipLabels"); },
  get not_text() { return t("binaryOrNonUtf8File"); },
  get unreadable() { return t("unreadable"); },
};
