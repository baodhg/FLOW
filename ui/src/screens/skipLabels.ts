export const SKIP_LABELS: Record<string, string> = {
  ignored: "Bị .gitignore loại",
  nested_repository: "Repo hoặc worktree lồng",
  not_regular: "Symlink hoặc tệp đặc biệt",
  secret_path: "Có thể chứa secret",
  hidden: "Dotfile",
  build_directory: "Thư mục build",
  lock_or_minified: "Lockfile hoặc minified",
  too_large: "Tệp quá lớn",
  not_text: "Tệp binary hoặc không phải UTF-8",
  unreadable: "Không đọc được",
};
