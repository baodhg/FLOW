import { useLayoutEffect, useRef, useSyncExternalStore } from "react";
import { exitText } from "../terminalText";
import type { TerminalSession } from "./terminalSession";

interface TerminalPaneProps {
  session: TerminalSession;
  isActive: boolean;
  isAlone: boolean;
  onSelect: () => void;
  onStartAgain: () => void;
}

export function TerminalPane({ session, isActive, isAlone, onSelect, onStartAgain }: TerminalPaneProps) {
  const slot = useRef<HTMLDivElement>(null);
  const state = useSyncExternalStore(session.watch, session.snapshot);

  useLayoutEffect(() => {
    const parent = slot.current;
    if (!parent) return;
    session.attach(parent);
    return () => session.detach(parent);
  }, [session]);

  useLayoutEffect(() => {
    session.onStartAgain = onStartAgain;
  });

  return (
    <div className="terminal-pane" data-active={(isActive && !isAlone) || undefined} onFocusCapture={onSelect} onPointerDownCapture={onSelect}>
      <div ref={slot} className="terminal-slot" />
      <span className="fl-hidden" role="status">
        {state.status === "exited" ? exitText(state.code, state.signal) : state.failure?.error.message}
      </span>
    </div>
  );
}
