import type { CSSProperties, ReactNode } from "react";
import { clamp } from "./classes";

export type ContextPartState = "waiting" | "read" | "cited";

export interface ContextPart {
  id: string;
  label: string;
  tokens: number;
  state: ContextPartState;
}

interface ContextStripProps {
  title: string;
  usage: ReactNode;
  parts: ContextPart[];
  budgetTokens: number;
  stateLabels: Record<ContextPartState, string>;
  omitted?: ReactNode;
}

export function ContextStrip({ title, usage, parts, budgetTokens, stateLabels, omitted }: ContextStripProps) {
  const used = parts.reduce((sum, part) => sum + part.tokens, 0);
  const share = budgetTokens > 0 ? clamp(used / budgetTokens, 0, 1) : 0;
  return (
    <section className="fl-card fl-context" aria-label={title}>
      <div className="fl-context-head">
        <b>{title}</b>
        <span>{usage}</span>
      </div>
      <div className="fl-context-track">
        <ul style={{ width: `${share * 100}%` }}>
          {parts.map((part) => {
            const name = `${part.label}, ${stateLabels[part.state]}`;
            return (
              <li key={part.id} className="fl-puff" data-state={part.state} data-tip={name} style={{ flexGrow: part.tokens } as CSSProperties}>
                <span className="fl-hidden">{name}</span>
              </li>
            );
          })}
        </ul>
      </div>
      {omitted && <p className="fl-note">{omitted}</p>}
    </section>
  );
}
