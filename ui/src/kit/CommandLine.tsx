import { useEffect, useRef, useState } from "react";
import { Button } from "./Button";
import { CheckIcon, CopyIcon } from "./icons";

type CopyState = "idle" | "copied" | "failed";
const RESET_MS = 2000;

interface CommandLineProps {
  command: string;
  labels: Record<CopyState, string>;
}

export function CommandLine({ command, labels }: CommandLineProps) {
  const code = useRef<HTMLElement>(null);
  const timer = useRef<number | undefined>(undefined);
  const [state, setState] = useState<CopyState>("idle");
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(command);
      setState("copied");
    } catch {
      if (code.current) window.getSelection()?.selectAllChildren(code.current);
      setState("failed");
    }
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setState("idle"), RESET_MS);
  };

  return (
    <div className="fl-command">
      <code ref={code}>{command}</code>
      <Button icon={state === "copied" ? <CheckIcon /> : <CopyIcon />} onClick={copy}>
        <span aria-live="polite">{labels[state]}</span>
      </Button>
    </div>
  );
}
