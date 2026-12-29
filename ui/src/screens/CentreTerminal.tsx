import { useEffect } from "react";
import type { KeyboardEvent } from "react";
import { IconButton, SplitDownIcon, SplitRightIcon, ToPanelIcon } from "../kit";
import { currentTab, panesOf } from "../terminalLayout";
import { AttachSelection } from "./AttachSelection";
import { TerminalOmitted } from "./TerminalOmitted";
import { TerminalPanes, useSessionStates } from "./TerminalPanel";
import type { Terminals } from "./useTerminals";
import { t } from "../language";

export function CentreTerminal({ terminals, isCurrent, onLower, onContext }: { terminals: Terminals; isCurrent: boolean; onLower: () => void; onContext: (text: string) => void }) {
  const tab = currentTab(terminals.tabs);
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
        <AttachSelection read={() => (active === undefined ? undefined : terminals.session(active)?.selectedText()) || undefined} onAttach={onContext} />
        <TerminalOmitted states={panesOf(tab.tree).map(states)} />
        <IconButton label={t("splitPaneRight")} shortcut="⌘D" onClick={() => terminals.split("row")}>
          <SplitRightIcon />
        </IconButton>
        <IconButton label={t("splitPaneDown")} shortcut="⇧⌘D" onClick={() => terminals.split("column")}>
          <SplitDownIcon />
        </IconButton>
        <IconButton label={t("moveToBottomPanel")} onClick={onLower}>
          <ToPanelIcon />
        </IconButton>
      </header>
      <TerminalPanes tab={tab} terminals={terminals} />
    </div>
  );
}
