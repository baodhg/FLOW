import { useLayoutEffect, useRef, useSyncExternalStore } from "react";
import { CloseIcon, IconButton, RefreshIcon, StatusIcon } from "../kit";
import { SCROLLBACK_LINES } from "./terminalSession";
import type { TerminalSession } from "./terminalSession";

const count = new Intl.NumberFormat("vi-VN");
const bytes = new Intl.NumberFormat("vi-VN", { style: "unit", unit: "byte", unitDisplay: "narrow", notation: "compact" });

interface TerminalPaneProps {
  session: TerminalSession;
  isActive: boolean;
  isAlone: boolean;
  canReopen: boolean;
  onSelect: () => void;
  onClose: () => void;
  onReopen: () => void;
}

export function TerminalPane({ session, isActive, isAlone, canReopen, onSelect, onClose, onReopen }: TerminalPaneProps) {
  const slot = useRef<HTMLDivElement>(null);
  const state = useSyncExternalStore(session.watch, session.snapshot);

  useLayoutEffect(() => {
    const parent = slot.current;
    if (!parent) return;
    session.attach(parent);
    return () => session.detach(parent);
  }, [session]);

  const ended = state.status === "exited" || state.status === "failed";
  const discarded = state.discardedBytes > 0 && `−${bytes.format(state.discardedBytes)}`;

  return (
    <div className="terminal-pane" data-active={(isActive && !isAlone) || undefined} onFocusCapture={onSelect} onPointerDownCapture={onSelect}>
      <div ref={slot} className="terminal-slot" />
      {!isAlone && !ended && (
        <IconButton className="terminal-pane-close" label="Đóng" shortcut={isActive ? "⌘W" : undefined} onClick={onClose}>
          <CloseIcon />
        </IconButton>
      )}
      {(ended || discarded || state.hasTrimmedLines) && (
        <div className="terminal-foot" role="status">
          {ended && <StatusIcon state={state.code === 0 ? "done" : "failed"} />}
          {state.status === "exited" && (
            <code>
              exit {state.code ?? "?"}
              {state.signal && ` ${state.signal}`}
            </code>
          )}
          {state.status === "failed" && <code data-tip={state.failure?.error.causes.join(" → ") || undefined}>{state.failure?.error.message}</code>}
          <span className="terminal-foot-gap" />
          {discarded && <span data-tip="Đầu ra bị bỏ">{discarded}</span>}
          {state.hasTrimmedLines && <span data-tip="Giới hạn cuộn">{count.format(SCROLLBACK_LINES)} dòng</span>}
          {ended && canReopen && (
            <IconButton label="Mở lại" onClick={onReopen}>
              <RefreshIcon />
            </IconButton>
          )}
          {ended && (
            <IconButton label="Đóng" shortcut={isActive ? "⌘W" : undefined} onClick={onClose}>
              <CloseIcon />
            </IconButton>
          )}
        </div>
      )}
    </div>
  );
}
