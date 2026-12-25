import { useLayoutEffect, useRef } from "react";
import type { TerminalSession } from "./terminalSession";

export function OutputMirror({ session, label }: { session: TerminalSession; label: string }) {
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => (root.current ? session.mirrorInto(root.current) : undefined), [session]);
  return <div ref={root} className="terminal-mirror" role="region" aria-label={label} />;
}
