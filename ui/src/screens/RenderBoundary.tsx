import { Component, useEffect, useState } from "react";
import type { ReactNode } from "react";
import { hideSecrets } from "../core";
import { Button, CloseIcon, RefreshIcon } from "../kit";
import { t } from "../language";
import { thrownText } from "../thrownText";

type HideSecrets = (text: string) => Promise<string>;
type ShownCause = { text: string } | { isUnchecked: true } | undefined;

interface RenderFailureProps {
  title: string;
  thrown: unknown;
  note?: string;
  hide?: HideSecrets;
  children: ReactNode;
}

export function RenderFailure({ title, thrown, note, hide = hideSecrets, children }: RenderFailureProps) {
  const [cause, setCause] = useState<ShownCause>();
  useEffect(() => {
    let isCurrent = true;
    const show = (next: ShownCause) => { if (isCurrent) setCause(next); };
    hide(thrownText(thrown)).then((text) => show({ text }), () => show({ isUnchecked: true }));
    return () => { isCurrent = false; };
  }, [thrown, hide]);
  return (
    <div className="fl-error render-failure" role="alert">
      <h3>{title}</h3>
      {cause && <p>{"text" in cause ? cause.text : t("causeHiddenUntilChecked")}</p>}
      {note && <p>{note}</p>}
      <div className="render-failure-actions">{children}</div>
    </div>
  );
}

interface RenderBoundaryProps {
  area: string;
  resetKey?: string;
  hide?: HideSecrets;
  onClose?: () => void;
  children: ReactNode;
}

interface Stopped {
  failure?: { thrown: unknown };
}

abstract class Boundary<Props> extends Component<Props, Stopped> {
  override state: Stopped = {};

  static getDerivedStateFromError(thrown: unknown): Stopped {
    return { failure: { thrown } };
  }
}

export class RenderBoundary extends Boundary<RenderBoundaryProps> {
  override componentDidUpdate(previous: RenderBoundaryProps) {
    if (this.state.failure && previous.resetKey !== this.props.resetKey) this.setState({ failure: undefined });
  }

  override render() {
    const { area, hide, onClose, children } = this.props;
    const { failure } = this.state;
    if (!failure) return children;
    return (
      <RenderFailure title={t("areaCouldNotBeShown", { area })} thrown={failure.thrown} hide={hide}>
        <Button icon={<RefreshIcon />} variant="primary" onClick={() => this.setState({ failure: undefined })}>{t("retry")}</Button>
        {onClose && <Button icon={<CloseIcon />} onClick={onClose}>{t("close")}</Button>}
      </RenderFailure>
    );
  }
}

interface WindowBoundaryProps {
  theme: string | null;
  hide?: HideSecrets;
  onReload?: () => void;
  children: ReactNode;
}

export class WindowBoundary extends Boundary<WindowBoundaryProps> {
  override render() {
    const { theme, hide, onReload = () => location.reload(), children } = this.props;
    const { failure } = this.state;
    if (!failure) return children;
    return (
      <main className="fl-root render-failure-window" data-theme={theme ?? (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light")}>
        <RenderFailure title={t("windowCouldNotBeShown")} thrown={failure.thrown} note={t("agentsKeepRunningReload")} hide={hide}>
          <Button icon={<RefreshIcon />} variant="primary" onClick={onReload}>{t("reloadWindow")}</Button>
        </RenderFailure>
      </main>
    );
  }
}
