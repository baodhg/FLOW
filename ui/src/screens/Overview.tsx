import type { Meta, OpenedFolder } from "../core";
import { Button, CodeSearchIcon, EmptyState, StepList } from "../kit";
import { count } from "../format";

const STATE_LABELS = { done: "xong", current: "đang chạy", waiting: "đang chờ", failed: "lỗi" };

export function Overview({ folder, lastRead, onSearch }: { folder: OpenedFolder; lastRead: Meta | undefined; onSearch: () => void }) {
  const summary = lastRead?.workspace;
  if (!summary || !lastRead?.page) {
    return (
      <section className="overview">
        <EmptyState title="Chưa đọc repo này">Tìm một từ trong {folder.name} thì số tệp đã đọc, dòng bị che và chỗ khớp hiện ở đây.</EmptyState>
        <Button icon={<CodeSearchIcon />} onClick={onSearch}>
          Mở tìm mã
        </Button>
      </section>
    );
  }
  return (
    <section className="overview">
      <h2>Lần đọc repo gần nhất</h2>
      <StepList
        label="Tiến trình đọc repo"
        stateLabels={STATE_LABELS}
        steps={[
          { id: "scan", label: "Quét tệp", detail: `${count(summary.files)} tệp`, state: "done" },
          { id: "redact", label: "Che dòng giống bí mật", detail: `${count(summary.redacted_lines)} dòng`, state: "done" },
          { id: "rank", label: "Xếp hạng đoạn khớp", detail: `${count(lastRead.page.total)} đoạn`, state: "done" },
        ]}
      />
      <Button icon={<CodeSearchIcon />} onClick={onSearch}>
        Mở tìm mã
      </Button>
    </section>
  );
}
