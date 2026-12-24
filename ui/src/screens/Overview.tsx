import type { Meta } from "../core";
import { Button, CodeSearchIcon, FlowMark } from "../kit";
import { count } from "../format";

export function Overview({ lastRead, onSearch }: { lastRead: Meta | undefined; onSearch: () => void }) {
  const summary = lastRead?.workspace;
  const search = (
    <Button icon={<CodeSearchIcon />} onClick={onSearch}>
      Tìm mã
    </Button>
  );
  if (!summary || !lastRead?.page) {
    return (
      <section className="overview app-start">
        <FlowMark size="large" />
        {search}
      </section>
    );
  }
  const skipped = Object.values(summary.skipped).reduce((sum, amount) => sum + amount, 0);
  return (
    <section className="overview">
      <dl className="overview-counts" aria-label="Lần đọc repo gần nhất">
        <div><dt>Tệp đã đọc</dt><dd>{count(summary.files)}</dd></div>
        <div><dt>Bỏ qua</dt><dd>{count(skipped)}</dd></div>
        <div><dt>Dòng bị che</dt><dd>{summary.redacted_lines_exact ? count(summary.redacted_lines) : `≥ ${count(summary.redacted_lines)}`}</dd></div>
        <div><dt>Đoạn khớp</dt><dd>{count(lastRead.page.total)}</dd></div>
      </dl>
      {search}
    </section>
  );
}
