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

- Issue đang mở có đúng một nhãn trạng thái. Issue mới luôn ở `needs-triage`; người giữ repo phân loại, viết tiêu chí rồi mới gắn `ready`.
- Quy ước nào máy kiểm được thì workflow phải kiểm: mục bắt buộc của mẫu, điều kiện `ready`, và tiêu chí được nhắc trong minh chứng. Người dùng yêu cầu ngày 2026-12-30: những gì đã tự đặt phải được dùng triệt để.
- Danh sách mục bắt buộc đọc từ chính tệp mẫu, không chép sang mã.
- PR đóng issue mà thiếu mục kiểm hoặc sót tiêu chí thì CI đỏ trước khi merge.
- Workflow `issues` kiểm mỗi lần đóng, thiếu minh chứng thì mở lại và nói thiếu gì. Quy tắc từng lý do đóng ở [CONTRIBUTING.md](../../CONTRIBUTING.md).
- Minh chứng có trước lần mở lại gần nhất không còn được tính.
- Loại việc ghi bằng Type của GitHub. Khu vực và mức ưu tiên ghi bằng nhãn. Không chép metadata vào thân issue.
- Không dùng bot đóng issue cũ. Issue thiếu thông tin quá 14 ngày do người giữ repo đóng tay.

## Hệ quả

- Workflow chỉ kiểm được hình thức. Nó không biết câu hỏi mở đã được trả lời chưa, hay tính năng đã có yêu cầu được chốt chưa. Minh chứng có đúng hay không vẫn do người giữ repo chịu trách nhiệm.
- Công cụ AI dùng tài khoản của người giữ repo thì GitHub không phân biệt được với chính người đó. Workflow gỡ `ready` nếu nhãn được gắn trong phút đầu sau khi tạo; ngoài ra, quy tắc cấm AI tự gắn `ready` và tự đóng issue chỉ là quy ước.
- Workflow chạy trên GitHub với quyền ghi issue, không thuộc sản phẩm và không đổi điều FLOW gửi ra ngoài máy.
