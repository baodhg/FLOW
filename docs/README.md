# Tài liệu FLOW

| Cần biết | Đọc |
|---|---|
| FLOW là gì, phạm vi, điều còn mở | [Tổng quan sản phẩm](product/overview.md) |
| Làm gì trước, khi nào được đi tiếp | [Lộ trình](product/roadmap.md) |
| Phát hành cái gì, kiểm gì trước khi công khai | [Phát hành](product/release.md) |
| Làm sao để nhiều người muốn đóng góp | [Thu hút người đóng góp](product/contributors.md) |
| Người ngoài dựng Desk và thử bàn giao qua hai worktree thế nào | [Phiếu thử bàn giao theo README](product/handoff-trial.md) |
| Giao diện trông ra sao, thao tác thế nào | [Thiết kế giao diện](product/design.md) |
| Ảnh và cách thử bản giao diện tạo phiên, giao việc theo Affect UI | [Nghiệm thu giao diện agent](product/agent-workbench-acceptance.md) |
| Yêu cầu và ai đã chốt | [Sổ yêu cầu](requirements/registry.yaml) |
| Một từ hoặc một trường dữ liệu nghĩa là gì | [Từ điển](product/dictionary.md) |
| Thư mục nào chứa gì, đặt tệp mới ở đâu | [Từ điển thư mục](architecture/structure.md) |
| Response, phân trang, metadata, lỗi, log | [Chuẩn đầu ra](architecture/output-contract.md) |
| Các tầng, module nào được dùng module nào | [Kiến trúc](architecture/overview.md) |
| Trạng thái nào do module nào giữ, khi nào mất | [Trạng thái](architecture/state.md) |
| Đã đo gì, ngày nào, trong điều kiện nào | [Số đo](architecture/measurements.md) |
| Cần bằng chứng gì để nghiệm thu kiến trúc | [Nghiệm thu kiến trúc](architecture/acceptance.md) |
| Dữ liệu và quyền được bảo vệ ra sao | [An toàn](architecture/security.md) |
| Vì sao chọn như vậy | [Sổ quyết định](decisions/README.md) |
| Ý tưởng ban đầu từ đâu ra | [Tóm tắt trao đổi gốc](sources/2026-12-23-chatgpt.md) |

## Mỗi điều ở một chỗ

- Yêu cầu chỉ ghi trong sổ yêu cầu; nơi khác dẫn mã REQ.
- Nghĩa của thuật ngữ và trường dữ liệu chỉ ghi trong từ điển.
- Lý do lựa chọn chỉ ghi trong ADR; nơi khác dẫn mã ADR.
- Cách dùng lệnh ở README gốc của repo.
- Tài liệu và mã lệch nhau thì sửa trong cùng PR.

## Khung của từng loại

| Loại | Trả lời câu hỏi | Khung | Khi hết đúng |
|---|---|---|---|
| Sản phẩm | Làm gì, cho ai | Tự do | Sửa tại chỗ |
| Kiến trúc | Hiện đang ghép thế nào | Tự do, chỉ mô tả hiện tại | Sửa tại chỗ |
| ADR | Vì sao chọn vậy | Trạng thái, Ngày, Yêu cầu, rồi Bối cảnh, Quyết định, Hệ quả | Viết ADR mới, bản cũ thành `Đã thay thế` |
| Yêu cầu | Phải đạt điều gì, ai chốt | Các trường ở mục dưới | Đổi khi người dùng chốt lại, ghi nguồn |
| Schema | Máy đọc dạng nào | Sinh từ mã | Sinh lại, không sửa tay |
| Số đo | Đã đo gì | Ngày, điều kiện, kết quả, điều chưa đo | Giữ nguyên, đo lại thì thêm mục mới |
| Nguồn | Ý tưởng từ đâu ra | Nguồn, ngày đọc | Giữ nguyên, ghi điều đã bỏ |

Quy tắc chung:

- Một tiêu đề cấp một mỗi tệp. Câu đầu nói tệp này để làm gì.
- Bảng cho điều cần tra, câu văn cho điều cần hiểu.
- Phần chưa có trong mã phải ghi rõ là chưa có.
- Số đo kèm ngày và điều kiện đo.
- Tài liệu mới phải có trong bảng đầu trang này.
- Tên tệp tiếng Anh, chữ thường, nối bằng gạch ngang.

## Đọc sổ yêu cầu

| Trường | Giá trị | Nghĩa |
|---|---|---|
| `decision` | `agreed` | Người dùng đã nói rõ |
| | `open` | Người dùng đã hỏi hoặc trả lời chưa đủ rõ, cần hỏi lại |
| | `proposed` | ChatGPT hoặc agent đề xuất, chưa được duyệt |
| `delivery` | `done`, `partial`, `planned` | Đã có, có một phần, chưa làm |
| `milestone` | `M0` đến `M5`, `later` | Theo [lộ trình](product/roadmap.md). Mốc phụ M2.5 dùng `later` và ghi rõ thời điểm trong `acceptance` |
| `missing` | `code`, `measurement`, `acceptance` | Chỉ có ở mục `partial`: còn thiếu mã, số đo hay người dùng nghiệm thu, kèm một câu nêu rõ thiếu gì |
| `evidence` | Đường dẫn | Mã, test hoặc tài liệu chứng minh |
