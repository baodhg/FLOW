import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { terminalFolders, toFailure } from "../core";
import type { Failure, OpenedFolder, TerminalFolders } from "../core";
import { BranchIcon, FolderIcon, IconButton, LockIcon, StatusIcon } from "../kit";

interface TerminalFolderMenuProps {
  folder: OpenedFolder | undefined;
  onPick: (path: string) => void;
}

export function TerminalFolderMenu({ folder, onPick }: TerminalFolderMenuProps) {
  const root = useRef<HTMLDivElement>(null);
  const [isOpen, setOpen] = useState(false);
  const [listing, setListing] = useState<TerminalFolders>();
  const [failure, setFailure] = useState<Failure>();

  useEffect(() => {
    if (!isOpen) return;
    let isCurrent = true;
    setListing(undefined);
    setFailure(undefined);
    terminalFolders().then(
      (answer) => isCurrent && setListing(answer.data),
      (reason: unknown) => isCurrent && setFailure(toFailure(reason)),
    );
    const onPointerDown = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    window.addEventListener("pointerdown", onPointerDown);
    return () => {
      isCurrent = false;
      window.removeEventListener("pointerdown", onPointerDown);
    };
  }, [isOpen, folder?.path]);

  useEffect(() => {
    if (listing) root.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
  }, [listing]);

  const close = () => {
    setOpen(false);
    root.current?.querySelector("button")?.focus();
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (!isOpen) return;
    if (event.key === "Escape") {
      event.preventDefault();
      return close();
    }
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const items = [...(root.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
    const step = event.key === "ArrowDown" ? 1 : -1;
    const index = items.indexOf(document.activeElement as HTMLElement);
    items[(index + step + items.length) % items.length]?.focus();
  };

  return (
    <div ref={root} className="terminal-menu" onKeyDown={onKeyDown}>
      <IconButton label="Repo, worktree" aria-haspopup="menu" aria-expanded={isOpen} disabled={!folder} onClick={() => setOpen(!isOpen)}>
        <BranchIcon />
      </IconButton>
      {isOpen && (
        <div className="terminal-menu-panel">
          {!listing && (
            <div className="terminal-foot" role="status">
              <StatusIcon state={failure ? "failed" : "current"} />
              {failure ? <code>{failure.error.message}</code> : <span className="fl-hidden">Đang đọc</span>}
            </div>
          )}
          {listing && (
            <ul role="menu" aria-label="Repo và worktree">
              {listing.folders.map(({ path, location, branch }) => (
                <li key={location} role="none">
                  <button
                    type="button"
                    role="menuitem"
                    aria-disabled={path === null || undefined}
                    data-tip={path === null ? `Ngoài thư mục đang mở. Mở ${location}` : undefined}
                    onClick={() => {
                      if (path === null) return;
                      setOpen(false);
                      onPick(path);
                    }}
                  >
                    {path === null ? <LockIcon /> : <FolderIcon />}
                    <span data-tip-overflow="">{location.split("/").pop()}</span>
                    <code data-tip-overflow="">{branch}</code>
                  </button>
                </li>
              ))}
            </ul>
          )}
          {listing && listing.skipped > 0 && (
            <div className="terminal-foot">
              <span data-tip="Bỏ qua: symlink hoặc repo không đọc được">−{listing.skipped}</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
