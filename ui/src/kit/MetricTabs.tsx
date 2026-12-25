import type { KeyboardEvent } from "react";

export interface MetricTab<T extends string> {
  id: T;
  label: string;
  value: string;
  level: number;
}

interface MetricTabsProps<T extends string> {
  label: string;
  tabs: MetricTab<T>[];
  value: T;
  panelId: string;
  onChange: (value: T) => void;
}

export function MetricTabs<T extends string>({ label, tabs, value, panelId, onChange }: MetricTabsProps<T>) {
  const current = tabs.findIndex((tab) => tab.id === value);
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    const next = step && tabs[(current + step + tabs.length) % tabs.length];
    if (!next) return;
    event.preventDefault();
    onChange(next.id);
    event.currentTarget.querySelector<HTMLElement>(`[data-tab="${next.id}"]`)?.focus();
  };
  return (
    <div className="fl-metrics" role="tablist" aria-label={label} style={{ gridTemplateColumns: `repeat(${tabs.length}, 1fr)` }} onKeyDown={move}>
      <i className="fl-metrics-thumb" style={{ width: `calc((100% - 6px) / ${tabs.length})`, transform: `translateX(${current * 100}%)` }} />
      {tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          data-tab={tab.id}
          aria-selected={tab.id === value}
          aria-controls={panelId}
          tabIndex={tab.id === value ? 0 : -1}
          onClick={() => onChange(tab.id)}
        >
          {tab.label}
          <b>{tab.value}</b>
          <i>
            <u style={{ width: `${Math.min(100, Math.max(0, tab.level))}%` }} />
          </i>
        </button>
      ))}
    </div>
  );
}
