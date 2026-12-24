import type { ReactNode } from "react";

interface AttentionCardProps {
  reference: string;
  age?: string;
  title: string;
  detail: string;
  active: boolean;
  children?: ReactNode;
}

export function AttentionCard({ reference, age, title, detail, active, children }: AttentionCardProps) {
  return (
    <article className="fl-attention-card" data-active={active || undefined}>
      <header>
        <span className="fl-reference">{reference}</span>
        {age && <small>{age}</small>}
      </header>
      <h3>{title}</h3>
      <p>{detail}</p>
      {active && children && <div className="fl-attention-actions">{children}</div>}
    </article>
  );
}
