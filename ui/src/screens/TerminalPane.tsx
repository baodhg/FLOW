import { useLayoutEffect, useRef, useSyncExternalStore } from "react";
import { Button, CloseIcon, IconButton, RefreshIcon, StatusIcon } from "../kit";
import { FailureNotice } from "./FailureNotice";
import { SCROLLBACK_LINES } from "./terminalSession";
import type { TerminalSession } from "./terminalSession";

const count = new Intl.NumberFormat("vi-VN");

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

  const reopen = canReopen && (
    <Button icon={<RefreshIcon />} onClick={onReopen}>
      Mở lại
    </Button>
  );
  const close = (
    <Button icon={<CloseIcon />} onClick={onClose}>
      Đóng
    </Button>
  );

  return (
    <div className="terminal-pane" data-active={(isActive && !isAlone) || undefined} onFocusCapture={onSelect} onPointerDownCapture={onSelect}>
      {!isAlone && (
        <div className="terminal-pane-bar">
          <span data-tip-overflow="">{session.place.label}</span>
          <IconButton label="Đóng ô này" shortcut={isActive ? "⌘W" : undefined} onClick={onClose}>
            <CloseIcon />
          </IconButton>
        </div>
      )}
      <div ref={slot} className="terminal-slot" />
      {(state.discardedBytes > 0 || state.hasTrimmedLines) && (
        <p className="terminal-note" role="status">
          {state.discardedBytes > 0 && <span>Đã bỏ {count.format(state.discardedBytes)} byte vì đầu ra tới nhanh hơn phần hiển thị.</span>}
          {state.hasTrimmedLines && <span>Chỉ giữ {count.format(SCROLLBACK_LINES)} dòng gần nhất.</span>}
        </p>
      )}
      {state.status === "exited" && (
        <div className="terminal-end" role="status">
          <StatusIcon state={state.code === 0 ? "done" : "failed"} />
          <b>Shell đã thoát</b>
          <dl>
            <dt>Mã thoát</dt>
            <dd>{state.code ?? "Không rõ"}</dd>
            {state.signal && (
              <>
                <dt>Tín hiệu</dt>
                <dd>{state.signal}</dd>
              </>
            )}
          </dl>
          {reopen}
          {close}
        </div>
      )}
      {state.status === "failed" && state.failure && (
        <div className="terminal-failure">
          <FailureNotice title="Terminal gặp lỗi" failure={state.failure}>
            <div className="terminal-failure-actions">
              {reopen}
              {close}
            </div>
          </FailureNotice>
        </div>
      )}
    </div>
  );
}
