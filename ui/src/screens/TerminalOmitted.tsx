import { useRef, useState } from "react";
import { count } from "../format";
import { byteSize } from "../terminalText";
import { SCROLLBACK_LINES } from "./terminalSession";
import type { SessionState } from "./terminalSession";
import { opensBelow, useDismiss } from "./useDismiss";
import { t } from "../language";

export function TerminalOmitted({ states }: { states: (SessionState | undefined)[] }) {
  const root = useRef<HTMLDivElement>(null);
  const [isOpen, setOpen] = useState(false);
  useDismiss(root, isOpen, () => setOpen(false));
  const discarded = states.reduce((sum, state) => sum + (state?.discardedBytes ?? 0), 0);
  const isTrimmed = states.some((state) => state?.hasTrimmedLines);
  if (discarded === 0 && !isTrimmed) return null;
  return (
    <div ref={root} className="terminal-menu" data-below={(isOpen && opensBelow(root)) || undefined}>
      <button type="button" className="terminal-omitted" aria-expanded={isOpen} aria-label={t("droppedOutput")} onClick={() => setOpen(!isOpen)}>
        {discarded > 0 ? `−${byteSize(discarded)}` : t("countLinesTerminalOmitted", { count: count(SCROLLBACK_LINES) })}
      </button>
      {isOpen && (
        <dl className="terminal-menu-panel terminal-omitted-panel">
          {discarded > 0 && (
            <div>
              <dt>{t("tooFastToDisplay")}</dt>
              <dd>−{count(discarded)} byte</dd>
            </div>
          )}
          {isTrimmed && (
            <div>
              <dt>{t("scrollLimitPerPane")}</dt>
              <dd>{t("countLinesTerminalOmitted", { count: count(SCROLLBACK_LINES) })}</dd>
            </div>
          )}
        </dl>
      )}
    </div>
  );
}
