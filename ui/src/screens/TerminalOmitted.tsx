import { useRef, useState } from "react";
import { count } from "../format";
import { byteSize } from "../terminalText";
import { SCROLLBACK_LINES } from "./terminalSession";
import type { SessionState } from "./terminalSession";
import { opensBelow, useDismiss } from "./useDismiss";

export function TerminalOmitted({ states }: { states: (SessionState | undefined)[] }) {
  const root = useRef<HTMLDivElement>(null);
  const [isOpen, setOpen] = useState(false);
  useDismiss(root, isOpen, () => setOpen(false));
  const discarded = states.reduce((sum, state) => sum + (state?.discardedBytes ?? 0), 0);
  const isTrimmed = states.some((state) => state?.hasTrimmedLines);
  if (discarded === 0 && !isTrimmed) return null;
  return (
    <div ref={root} className="terminal-menu" data-below={(isOpen && opensBelow(root)) || undefined}>
      <button type="button" className="terminal-omitted" aria-expanded={isOpen} aria-label="Đầu ra bị bỏ" onClick={() => setOpen(!isOpen)}>
        {discarded > 0 ? `−${byteSize(discarded)}` : `${count(SCROLLBACK_LINES)} dòng`}
      </button>
      {isOpen && (
        <dl className="terminal-menu-panel terminal-omitted-panel">
          {discarded > 0 && (
            <div>
              <dt>Hiện không kịp</dt>
              <dd>−{count(discarded)} byte</dd>
            </div>
          )}
          {isTrimmed && (
            <div>
              <dt>Giới hạn cuộn mỗi ô</dt>
              <dd>{count(SCROLLBACK_LINES)} dòng</dd>
            </div>
          )}
        </dl>
      )}
    </div>
  );
}
