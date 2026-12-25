import type { ReactNode } from "react";
import type { Failure } from "../core";
import { ErrorNotice } from "../kit";

const DESCRIPTIONS: Record<string, string> = {
  invalid_argument: "Lõi từ chối yêu cầu này. Nguyên nhân nằm ở phần chi tiết.",
  cursor_invalid: "Trang kế không thuộc câu tìm này. Tìm lại để xem từ đầu.",
  cursor_stale: "Repo đã đổi sau trang trước. Tìm lại để xem từ đầu.",
  workspace_unreadable: "Không mở được thư mục đã chọn. Kiểm quyền đọc hoặc mở thư mục khác.",
};

export function FailureNotice({ title, failure, children }: { title: string; failure: Failure; children?: ReactNode }) {
  return (
    <ErrorNotice
      title={title}
      description={DESCRIPTIONS[failure.error.code] ?? "Nguyên nhân nằm ở phần chi tiết."}
      error={failure.error}
      requestId={failure.meta.request_id}
      labels={{ details: "Chi tiết", code: "Mã lỗi", message: "Nội dung", causes: "Nguyên nhân", requestId: "Mã yêu cầu" }}
    >
      {children}
    </ErrorNotice>
  );
}
