# Tổng quan sản phẩm

## FLOW là gì

Trợ lý lập trình chạy hoàn toàn trên máy của người dùng. FLOW tìm đúng mã, ghép với luật và quyết định của dự án, rồi để model chạy tại chỗ trả lời và, về sau, đề xuất sửa mã.

Người dùng đầu tiên là chủ dự án: một lập trình viên fullstack dùng MacBook Pro M6 32 GB, làm nhiều repo cùng lúc và thường chạy Docker cùng trình soạn thảo.

Người dùng có thể làm việc trực tiếp với FLOW. Từ mốc M2.5, kế hoạch là cho agent và trình soạn thảo dùng chung khả năng tìm mã và ghép ngữ cảnh qua MCP (REQ-018). Các công cụ này sẽ dùng cùng lõi với CLI. Khả năng hỏi model tại máy qua MCP sẽ được bổ sung sau khi kiểm chứng chất lượng hỏi đáp.

## Vấn đề cần giải

- Agent trên mây có hạn mức và cần gửi mã ra ngoài.
- Model nhỏ chạy tại chỗ không biết quy ước, nghiệp vụ và quyết định cũ của dự án.
- Máy 32 GB không đủ chỗ cho model lớn, context dài và môi trường phát triển cùng lúc.

Cách tiếp cận: model có thể thay, kiến thức dự án thì giữ. Phần FLOW đầu tư là tìm kiếm, ghép ngữ cảnh, kiểm chứng và đo đạc.

## Hai dự án

| | FLOW (repo này) | FLOW Harness |
|---|---|---|
| Vai trò | Tìm mã, chạy model, thực thi trên máy | Quy trình, luật, plan, ghi nhớ cho agent |
| Lệnh | `flow-local` | `flow` |
| Công nghệ | Rust | JavaScript, không phụ thuộc npm |
| Quan hệ | Đọc từ Harness nếu có | Không cần biết FLOW |

Repo Harness trước đây mang tên FLOW, nay là `baodhg/FLOW-Harness`. Tài liệu cũ nhắc `baodhg/FLOW` hoặc `flow-local` cần hiểu theo bảng này.

## Hiện có gì

Bản nền 0.1 chỉ đọc: `doctor`, `search`, `context`, `bench`. Chưa hỏi đáp bằng model, chưa sửa mã, model mặc định đã chọn theo số đo thật (xem [lộ trình](roadmap.md)).

## Không làm lúc này

- Viết mã tích hợp riêng cho từng sản phẩm. Lõi truy xuất vẫn tách được để dùng lại (REQ-006).
- Dịch vụ trên mây, tài khoản, đồng bộ nhiều máy.
- Tự huấn luyện model từ đầu.
- Gợi ý khi gõ (REQ-003).
- Giao diện trong trình duyệt và trang giới thiệu, cho tới khi M2 qua cổng (ADR-0010). Desk làm trong mốc W, song song M2 (ADR-0014).

## Điều còn mở

| Câu hỏi | Ảnh hưởng | Cần chốt trước |
|---|---|---|
| Tên công khai; tên lệnh `flow` trùng công cụ Flow của Facebook | Khả năng tìm thấy, tên gói khi phát hành | Khi giới thiệu rộng |
