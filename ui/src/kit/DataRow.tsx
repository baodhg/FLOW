import type { ReactNode } from "react";

interface DataRowProps {
  label: string;
  detail?: string;
  children: ReactNode;
}

export function DataRow({ label, detail, children }: DataRowProps) {
  return (
    <div className="fl-row">
      <div>
        <b>{label}</b>
        {detail && <small>{detail}</small>}
      </div>
      <div className="fl-row-value">{children}</div>
    </div>
  );
}
