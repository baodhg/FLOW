import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { terminalFolders, toFailure } from "../core";
import type { Failure, OpenedFolder, TerminalFolders } from "../core";
import { FolderIcon, IconButton, Kbd, LockIcon, PlusIcon, StatusIcon } from "../kit";
import type { SessionPlace } from "./terminalSession";
import { opensBelow, useDismiss } from "./useDismiss";

interface TerminalFolderMenuProps {
  folder: OpenedFolder | undefined;
  current: SessionPlace | undefined;
  onPick: (path: string) => void;
}

export function TerminalFolderMenu({ folder, current, onPick }: TerminalFolderMenuProps) {
  const root = useRef<HTMLDivElement>(null);
  const [isOpen, setOpen] = useState(false);
  const [listing, setListing] = useState<TerminalFolders>();
  const [failure, setFailure] = useState<Failure>();
  useDismiss(root, isOpen, () => setOpen(false));

  useEffect(() => {
    if (!isOpen) return;
    let isCurrent = true;
    root.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
    setListing(undefined);
    setFailure(undefined);
    terminalFolders().then(
      (answer) => isCurrent && setListing(answer.data),
      (reason: unknown) => isCurrent && setFailure(toFailure(reason)),
    );
    return () => {
      isCurrent = false;
    };
  }, [isOpen, folder?.path]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (!isOpen || (event.key !== "ArrowDown" && event.key !== "ArrowUp")) return;
    event.preventDefault();
    const items = [...(root.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
    const step = event.key === "ArrowDown" ? 1 : -1;
    const index = items.indexOf(document.activeElement as HTMLElement);
    items[(index + step + items.length) % items.length]?.focus();
  };

  const item = (path: string | null, name: string | undefined, icon: ReactNode, detail: ReactNode, reason?: string) => (
    <li key={path ?? reason} role="none">
      <button
        type="button"
        role="menuitem"
        aria-disabled={path === null || undefined}
        data-tip={reason}
        onClick={() => {
          if (path === null) return;
          setOpen(false);
          onPick(path);
        }}
      >
        {icon}
        <span data-tip-overflow="">{name}</span>
        {detail}
      </button>
    </li>
  );
  const others = listing?.folders.filter(({ path }) => path !== current?.path) ?? [];

  return (
    <div ref={root} className="terminal-menu" data-below={(isOpen && opensBelow(root)) || undefined} onKeyDown={onKeyDown}>
      <IconButton label="Terminal mới" shortcut="⌘T" aria-haspopup="menu" aria-expanded={isOpen} disabled={!folder} onClick={() => setOpen(!isOpen)}>
        <PlusIcon />
      </IconButton>
      {isOpen && current && folder && (
        <div className="terminal-menu-panel">
          <ul role="menu" aria-label="Terminal mới">
            {item(current.path, current.path.split("/").pop() || folder.name, <FolderIcon />, <Kbd>⌘T</Kbd>)}
            {others.length > 0 && <li role="separator" />}
            {others.map(({ path, location, branch }) =>
              item(
                path,
                location.split("/").pop(),
                path === null ? <LockIcon /> : <FolderIcon />,
                <code data-tip-overflow="">{branch}</code>,
                path === null ? `Ngoài thư mục đang mở. Mở ${location}` : undefined,
              ),
            )}
          </ul>
          {!listing && (
            <div className="terminal-menu-note" role="status">
              <StatusIcon state={failure ? "failed" : "current"} />
              {failure ? <code>{failure.error.message}</code> : <span className="fl-hidden">Đang đọc</span>}
            </div>
          )}
          {listing && listing.skipped > 0 && (
            <div className="terminal-menu-note">
              <span data-tip="Bỏ qua: symlink hoặc repo không đọc được">−{listing.skipped}</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
