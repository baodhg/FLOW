import type { ReactNode } from "react";

export interface Crumb {
  label: string;
  onSelect?: () => void;
}

interface PageHeaderProps {
  pathLabel: string;
  path: Crumb[];
  title: string;
  actions?: ReactNode;
}

export function PageHeader({ pathLabel, path, title, actions }: PageHeaderProps) {
  return (
    <header className="fl-page-head">
      <div className="fl-page-title">
        {path.length > 0 && (
        <nav aria-label={pathLabel}>
          <ol>
            {path.map((crumb, index) => (
              <li key={`${index}-${crumb.label}`}>
                {crumb.onSelect ? (
                  <button type="button" onClick={crumb.onSelect}>
                    {crumb.label}
                  </button>
                ) : (
                  <span>{crumb.label}</span>
                )}
              </li>
            ))}
          </ol>
        </nav>
        )}
        <h1>{title}</h1>
      </div>
      {actions}
    </header>
  );
}
