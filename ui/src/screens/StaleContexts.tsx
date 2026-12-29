import { contextExcerpt, excerptSource } from "../agentWorkflow";
import type { ContextAttachment } from "../agentWorkflow";
import type { StaleContext } from "../contextFreshness";
import { Button, CheckIcon, ClockIcon } from "../kit";
import { t } from "../language";

interface StaleContextsProps {
  attachments: ContextAttachment[];
  stale: StaleContext[];
  onKeep: (index: number) => void;
  onUse: (index: number, current: ContextAttachment) => void;
}

function Version({ title, attachment }: { title: string; attachment: ContextAttachment }) {
  const { content, omissions } = contextExcerpt(attachment);
  return (
    <div>
      <b>{title}</b>
      <pre tabIndex={0}><code>{content}</code></pre>
      <small>{omissions}</small>
    </div>
  );
}

export function StaleContexts({ attachments, stale, onKeep, onUse }: StaleContextsProps) {
  return stale.map(({ index, current, problem }) => {
    const picked = attachments[index];
    if (!picked) return null;
    const isGone = current?.lines.length === 0;
    return (
      <section key={index} className="aw-stale" role="alert">
        <p><code>{excerptSource(picked)}</code> {current ? t(isGone ? "contextLinesGone" : "contextChanged") : t("contextUnreadable", { error: problem ?? "" })}</p>
        <div className="aw-stale-versions">
          <Version title={t("pickedVersion")} attachment={picked} />
          {current && !isGone && <Version title={t("currentVersion")} attachment={current} />}
        </div>
        <footer>
          <Button icon={<ClockIcon />} onClick={() => onKeep(index)}>{t("keepPickedVersion")}</Button>
          {current && !isGone && <Button variant="primary" icon={<CheckIcon />} onClick={() => onUse(index, current)}>{t("useCurrentVersion")}</Button>}
        </footer>
      </section>
    );
  });
}
