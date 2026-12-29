import type { Meta } from "../core";
import { count } from "../format";
import { t } from "../language";

export function Overview({ lastRead }: { lastRead: Meta | undefined }) {
  const summary = lastRead?.workspace;
  if (!summary || !lastRead?.page) return null;
  const skipped = Object.values(summary.skipped).reduce((sum, amount) => sum + amount, 0);
  return (
    <section className="overview">
      <dl className="overview-counts" aria-label={t("latestRepoRead")}>
        <div><dt>{t("filesReadOverview")}</dt><dd>{count(summary.files)}</dd></div>
        <div><dt>{t("skipped")}</dt><dd>{count(skipped)}</dd></div>
        <div><dt>{t("redactedLines")}</dt><dd>{summary.redacted_lines_exact ? count(summary.redacted_lines) : `≥ ${count(summary.redacted_lines)}`}</dd></div>
        <div><dt>{t("matchingPassages")}</dt><dd>{count(lastRead.page.total)}</dd></div>
      </dl>
    </section>
  );
}
