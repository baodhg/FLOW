import { useEffect, useState } from "react";
import type { KeyboardEvent } from "react";
import { Button, IconButton, SplitDownIcon, SplitRightIcon, ToPanelIcon } from "../kit";
import { currentTab, panesOf } from "../terminalLayout";
import { TerminalOmitted } from "./TerminalOmitted";
import { TerminalPanes, useSessionStates } from "./TerminalPanel";
import type { Terminals } from "./useTerminals";

export function CentreTerminal({ terminals, isCurrent, onLower, onContext }: { terminals: Terminals; isCurrent: boolean; onLower: () => void; onContext: (text: string) => void }) {
  const tab = currentTab(terminals.tabs);
  const [problem, setProblem] = useState<string>();
  const states = useSessionStates(terminals);
  const { active } = terminals;
  useEffect(() => {
    if (isCurrent && active !== undefined) terminals.session(active)?.focus();
  }, [isCurrent, active]);
  if (!tab) return null;
  const onKeyDown = (event: KeyboardEvent) => {
    if (!event.metaKey || event.ctrlKey || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key === "d") terminals.split(event.shiftKey ? "column" : "row");
    else if (key === "w" && !event.shiftKey) terminals.close(tab.active);
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <div className="ws-terminal" onKeyDownCapture={onKeyDown}>
      <header className="ws-bar">
        <i />
        <Button icon={null} onMouseDown={(event) => event.preventDefault()} onClick={() => {
          const text = active === undefined ? "" : terminals.session(active)?.selectedText();
          if (text) { setProblem(undefined); onContext(text); }
          else setProblem("Hãy chọn đoạn đầu ra trong terminal trước khi kèm ngữ cảnh.");
        }}>Kèm đoạn đã chọn</Button>
        <TerminalOmitted states={panesOf(tab.tree).map(states)} />
        <IconButton label="Chia ô sang phải" shortcut="⌘D" onClick={() => terminals.split("row")}>
          <SplitRightIcon />
        </IconButton>
        <IconButton label="Chia ô xuống dưới" shortcut="⇧⌘D" onClick={() => terminals.split("column")}>
          <SplitDownIcon />
        </IconButton>
        <IconButton label="Đưa xuống khung dưới" onClick={onLower}>
          <ToPanelIcon />
        </IconButton>
      </header>
      {problem && <p className="ws-problem" role="alert">{problem}</p>}
      <TerminalPanes tab={tab} terminals={terminals} />
    </div>
  );
}
