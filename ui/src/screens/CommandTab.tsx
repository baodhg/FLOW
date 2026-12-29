import { useEffect, useState, useSyncExternalStore } from "react";
import { stopWorktreeCommand, toFailure } from "../core";
import { Button, StatusIcon, StopIcon } from "../kit";
import type { StatusIconState } from "../kit";
import { commandName, commandText } from "../worktreeCommands";
import type { NamedCommand } from "../worktreeCommands";
import { TerminalOmitted } from "./TerminalOmitted";
import { TerminalPane } from "./TerminalPane";
import type { TerminalSession } from "./terminalSession";
import { t } from "../language";

const ICONS: Record<NamedCommand["state"], StatusIconState> = { running: "current", done: "done", failed: "failed", timed_out: "failed", stopped: "idle" };
const nothing = () => undefined;

export const CommandState = ({ command }: { command: NamedCommand }) => <StatusIcon state={ICONS[command.state]} />;

interface CommandTabProps {
  command: NamedCommand;
  terminal: TerminalSession;
  isCurrent: boolean;
  onChanged: () => Promise<void>;
}

export function CommandTab({ command, terminal, isCurrent, onChanged }: CommandTabProps) {
  const [problem, setProblem] = useState<string>();
  const state = useSyncExternalStore(terminal.watch, terminal.snapshot);
  useEffect(() => {
    if (isCurrent) terminal.focus();
  }, [terminal, isCurrent]);
  const stop = async () => {
    try {
      await stopWorktreeCommand(command.terminal);
      setProblem(undefined);
      await onChanged();
    } catch (reason) {
      const { message, causes } = toFailure(reason).error;
      setProblem([message, ...causes].join(": "));
    }
  };
  return (
    <div className="ws-agent">
      <header className="ws-bar">
        <CommandState command={command} />
        <span role="status">{`${commandName(command.kind)} ${commandText(command)}`}</span>
        <i />
        <TerminalOmitted states={[state]} />
        {command.state === "running" && (
          <Button icon={<StopIcon />} onClick={() => void stop()}>
            {t("stop")}
          </Button>
        )}
      </header>
      {problem && (
        <p className="ws-problem" role="alert">
          <StatusIcon state="failed" />
          <span>{problem}</span>
        </p>
      )}
      <TerminalPane session={terminal} isActive isAlone onSelect={nothing} onStartAgain={nothing} />
    </div>
  );
}
