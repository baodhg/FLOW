import type { ReactNode } from "react";
import { IconButton } from "./Button";
import { FlowMark } from "./FlowMark";
import { SidebarIcon } from "./icons";

interface SidebarProps {
  label: string;
  toggleLabel: string;
  toggleShortcut?: string;
  collapsed: boolean;
  onToggle: () => void;
  children: ReactNode;
  footer?: ReactNode;
}

export function Sidebar({ label, toggleLabel, toggleShortcut, collapsed, onToggle, children, footer }: SidebarProps) {
  return (
    <nav className="fl-card fl-sidebar" aria-label={label}>
      <div className="fl-sidebar-top">
        <span className="fl-brand">
          <FlowMark />
          <b>FLOW</b>
        </span>
        <IconButton className="fl-sidebar-toggle" label={toggleLabel} shortcut={toggleShortcut} aria-expanded={!collapsed} onClick={onToggle}>
          <SidebarIcon />
        </IconButton>
      </div>
      {children}
      {footer && <div className="fl-sidebar-footer">{footer}</div>}
    </nav>
  );
}

export function SidebarSection({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="fl-sidebar-section" aria-label={title}>
      {title && <h2>{title}</h2>}
      {children}
    </section>
  );
}

interface SidebarItemProps {
  icon: ReactNode;
  label: string;
  current?: boolean;
  expanded?: boolean;
  count?: number;
  attentionLabel?: string;
  onClick: () => void;
}

export function SidebarItem({ icon, label, current, expanded, count, attentionLabel, onClick }: SidebarItemProps) {
  const name = [label, count, attentionLabel].filter((part) => part !== undefined).join(", ");
  return (
    <button type="button" className="fl-sidebar-item" aria-label={name} data-tip-side="right" aria-current={current ? "page" : undefined} aria-expanded={expanded} onClick={onClick}>
      {icon}
      <span>{label}</span>
      {(count !== undefined || attentionLabel) && <b className="fl-count" data-attention={attentionLabel ? true : undefined}>{count}</b>}
    </button>
  );
}
