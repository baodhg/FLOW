import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { terminalFolders, toFailure } from "../core";
import type { Failure, OpenedFolder, TerminalFolders } from "../core";
import { BranchIcon, FolderIcon, IconButton } from "../kit";
import { FailureNotice } from "./FailureNotice";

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
    if (listing) root.current?.querySelector<HTMLElement>("[role=menuitem]:not(:disabled)")?.focus();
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
    const items = [...(root.current?.querySelectorAll<HTMLElement>("[role=menuitem]:not(:disabled)") ?? [])];
    const step = event.key === "ArrowDown" ? 1 : -1;
    const index = items.indexOf(document.activeElement as HTMLElement);
    items[(index + step + items.length) % items.length]?.focus();
  };

  return (
    <div ref={root} className="terminal-menu" onKeyDown={onKeyDown}>
      <IconButton label="Mở terminal ở repo hoặc worktree khác" aria-haspopup="menu" aria-expanded={isOpen} disabled={!folder} onClick={() => setOpen(!isOpen)}>
        <BranchIcon />
      </IconButton>
      {isOpen && (
        <div className="terminal-menu-panel">
          <h3>Mở terminal ở</h3>
          {!listing && !failure && <p>Đang đọc danh sách repo và worktree.</p>}
          {failure && <FailureNotice title="Chưa đọc được danh sách" failure={failure} />}
          {listing && (
            <>
              <ul role="menu" aria-label="Repo và worktree">
                {listing.folders.map(({ path, location, branch }) => (
                  <li key={location} role="none">
                    <button
                      type="button"
                      role="menuitem"
                      disabled={path === null}
                      onClick={() => {
                        if (path === null) return;
                        setOpen(false);
                        onPick(path);
                      }}
                    >
                      <FolderIcon />
                      <span>
                        <b>{location.split("/").pop()}</b>
                        <small>{path === null ? `Nằm ngoài thư mục đang mở. Mở ${location} để dùng.` : (branch ?? "Không ở nhánh nào")}</small>
                      </span>
                    </button>
                  </li>
                ))}
              </ul>
              {listing.skipped > 0 && <p>Bỏ qua {listing.skipped} mục: liên kết tượng trưng hoặc repo không đọc được.</p>}
            </>
          )}
        </div>
      )}
    </div>
  );
}
