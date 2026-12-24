import { StatusIcon } from "./StatusIcon";
import type { StatusIconState } from "./StatusIcon";
import type { Tone } from "./types";

const TONE_STATE: Record<Tone, StatusIconState> = { pass: "done", fail: "failed", idle: "idle" };

export function Tag({ tone, children }: { tone: Tone; children: string }) {
  const iconOnly = tone === "pass";
  return (
    <span className={`fl-tag fl-tag-${tone}`} data-tip={iconOnly && typeof children === "string" ? children : undefined}>
      <StatusIcon state={TONE_STATE[tone]} />
      <span className={iconOnly ? "fl-hidden" : undefined}>{children}</span>
    </span>
  );
}
