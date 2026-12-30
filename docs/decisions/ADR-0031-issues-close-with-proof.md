# ADR-0031: Issue chỉ đóng khi có minh chứng

- Trạng thái: Đã chốt
- Ngày: 2026-12-30
- Yêu cầu: REQ-019, REQ-054

## Bối cảnh

Repo công khai có mẫu issue nhưng chưa có luật phân loại và đóng issue. Người dùng còn cho công cụ AI soát mã rồi tạo issue qua MCP của GitHub. Issue tạo qua API không đi qua mẫu, nên không tự có nhãn, Type hay cấu trúc.

netverse3d có 516 issue vào ngày 2026-12-30. Repo đó bắt mọi PR gắn issue và bắt đủ Milestone, Priority, Effort. Cách này hợp với nhóm kín; người ngoài không có quyền đặt metadata.

## Quyết định

Người dùng chốt:

- PR không bắt buộc gắn issue.
- Đóng issue phải có minh chứng.
- Công cụ AI được tạo issue qua MCP của GitHub.

Cách làm:

- Issue mới luôn có `needs-triage` và không có `ready`. Người giữ repo phân loại, viết tiêu chí rồi mới gắn `ready`.
- Workflow `issues` kiểm mỗi lần đóng, thiếu minh chứng thì mở lại và nói thiếu gì. Quy tắc từng lý do đóng ở [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Minh chứng có trước lần mở lại gần nhất không còn được tính.
- Loại việc ghi bằng Type của GitHub. Khu vực và mức ưu tiên ghi bằng nhãn. Không chép metadata vào thân issue.
- Không dùng bot đóng issue cũ. Issue thiếu thông tin quá 14 ngày do người giữ repo đóng tay.

## Hệ quả

- Workflow chỉ kiểm được hình thức: có PR đã merge kèm mục kiểm, hoặc có bình luận dẫn tới thứ kiểm lại được. Minh chứng có đúng hay không vẫn do người giữ repo chịu trách nhiệm.
- Công cụ AI dùng tài khoản của người giữ repo thì GitHub không phân biệt được với chính người đó. Quy tắc cấm AI tự gắn `ready` và tự đóng issue vì vậy chỉ là quy ước.
- Workflow chạy trên GitHub với quyền ghi issue, không thuộc sản phẩm và không đổi điều FLOW gửi ra ngoài máy.
