# Tài liệu FLOW

| Cần biết | Đọc |
|---|---|
| FLOW là gì, phạm vi, điều còn mở | [Tổng quan sản phẩm](product/overview.md) |
| Làm gì trước, khi nào được đi tiếp | [Lộ trình](product/roadmap.md) |
| Làm sao để nhiều người muốn đóng góp | [Thu hút người đóng góp](product/contributors.md) |
| Yêu cầu và ai đã chốt | [Sổ yêu cầu](requirements/registry.yaml) |
| Một từ hoặc một trường dữ liệu nghĩa là gì | [Từ điển](product/dictionary.md) |
| Tệp nào làm việc gì, đặt tệp mới ở đâu | [Cây thư mục](architecture/structure.md) |
| Response, phân trang, metadata, lỗi, log | [Chuẩn đầu ra](architecture/output-contract.md) |
| Các phần ghép với nhau thế nào | [Kiến trúc](architecture/overview.md) |
| Dữ liệu và quyền được bảo vệ ra sao | [An toàn](architecture/security.md) |
| Vì sao chọn như vậy | [Sổ quyết định](decisions/README.md) |
| Ý tưởng ban đầu từ đâu ra | [Tóm tắt trao đổi gốc](sources/2026-12-23-chatgpt.md) |

## Mỗi điều ở một chỗ

- Yêu cầu chỉ ghi trong sổ yêu cầu; nơi khác dẫn mã REQ.
- Nghĩa của thuật ngữ và trường dữ liệu chỉ ghi trong từ điển.
- Lý do lựa chọn chỉ ghi trong ADR; nơi khác dẫn mã ADR.
- Cách dùng lệnh ở README gốc của repo.
- Tài liệu và mã lệch nhau thì sửa trong cùng PR.

## Đọc sổ yêu cầu

| Trường | Giá trị | Nghĩa |
|---|---|---|
| `decision` | `agreed` | Người dùng đã nói rõ |
| | `open` | Người dùng đã hỏi hoặc trả lời chưa đủ rõ, cần hỏi lại |
| | `proposed` | ChatGPT hoặc agent đề xuất, chưa được duyệt |
| `delivery` | `done`, `partial`, `planned` | Đã có, có một phần, chưa làm |
| `milestone` | `M0` đến `M6`, `later` | Theo [lộ trình](product/roadmap.md) |
| `evidence` | Đường dẫn | Mã, test hoặc tài liệu chứng minh |
