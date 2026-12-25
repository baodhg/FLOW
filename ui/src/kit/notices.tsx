import type { ReactNode } from "react";
import { FlowMark } from "./FlowMark";
import type { ErrorBody } from "./types";

export function EmptyState({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="fl-empty">
      <FlowMark size="large" />
      <b>{title}</b>
      {children && <p>{children}</p>}
    </div>
  );
}

export function Banner({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <div className="fl-banner" role="status">
      <i className="fl-attention" />
      <span>{children}</span>
      {action}
    </div>
  );
}

export function Toast({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className="fl-toast" role="status">
      <b>{title}</b>
      {children}
    </div>
  );
}

interface ErrorNoticeProps {
  title: string;
  description: ReactNode;
  error: ErrorBody;
  requestId: string;
  labels: { details: string; code: string; message: string; causes: string; requestId: string };
  children?: ReactNode;
}

export function ErrorNotice({ title, description, error, requestId, labels, children }: ErrorNoticeProps) {
  return (
    <div className="fl-error">
      <div className="fl-error-message" role="alert">
        <h3>{title}</h3>
        <p>{description}</p>
      </div>
      {children}
      <details>
        <summary>{labels.details}</summary>
        <dl>
          <dt>{labels.code}</dt>
          <dd>{error.code}</dd>
          <dt>{labels.message}</dt>
          <dd>{error.message}</dd>
          {error.causes.length > 0 && (
            <>
              <dt>{labels.causes}</dt>
              <dd>{error.causes.join(" → ")}</dd>
            </>
          )}
          <dt>{labels.requestId}</dt>
          <dd>{requestId}</dd>
        </dl>
      </details>
    </div>
  );
}
