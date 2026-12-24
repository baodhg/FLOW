import { useRef } from "react";
import type { KeyboardEvent } from "react";
import { clamp } from "./classes";
import type { Hit } from "./types";

interface HitListProps {
  label: string;
  hits: Hit[];
  selected: number;
  onSelect: (index: number) => void;
  formatScore: (score: number) => string;
}

export function HitList({ label, hits, selected, onSelect, formatScore }: HitListProps) {
  const list = useRef<HTMLUListElement>(null);
  const tabStop = clamp(selected, 0, hits.length - 1);
  const best = Math.max(0, ...hits.map((hit) => hit.score));

  const onKeyDown = (event: KeyboardEvent) => {
    const target = { ArrowDown: selected + 1, ArrowUp: selected - 1, Home: 0, End: hits.length - 1 }[event.key];
    if (target === undefined || hits.length === 0) return;
    event.preventDefault();
    const next = clamp(target, 0, hits.length - 1);
    onSelect(next);
    (list.current?.children[next] as HTMLElement | undefined)?.focus();
  };

  return (
    <ul ref={list} className="fl-hits" role="listbox" aria-label={label} onKeyDown={onKeyDown}>
      {hits.map((hit, index) => {
        const name = `${hit.path}:${hit.start_line}`;
        return (
          <li key={name} role="option" aria-selected={index === selected} tabIndex={index === tabStop ? 0 : -1} onClick={() => onSelect(index)}>
            <code className="fl-hit-name" data-tip-overflow="">
              <span className="fl-hit-path"><bdi>{hit.path}</bdi></span>
              <span>:{hit.start_line}</span>
            </code>
            <span className="fl-meter" aria-hidden="true">
              <i style={{ width: `${best > 0 ? (hit.score / best) * 100 : 0}%` }} />
            </span>
            <span className="fl-number">{formatScore(hit.score)}</span>
          </li>
        );
      })}
    </ul>
  );
}
