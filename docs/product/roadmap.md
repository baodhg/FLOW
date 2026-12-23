# Lộ trình

Trạng thái: người dùng đã duyệt ngày 2026-12-23. Đang ở M1.

Mỗi mốc có cổng đo. Không qua cổng thì dừng lại đổi hướng, không đi tiếp. Các ngưỡng đã duyệt, xem lại sau lần đo đầu tiên.

| Mốc | Kết quả người dùng nhận | Cổng để qua |
|---|---|---|
| M0 Nền | Tìm mã, ghép ngữ cảnh, đo máy | Test và lint sạch trên macOS và Linux |
| M1 Chọn model | Biết model và context nào hợp máy 32 GB | Xem cổng M1 bên dưới |
| M2 Hỏi đáp chỉ đọc | `ask` trả lời kèm `tệp:dòng` | Mọi trích dẫn trỏ tới dòng có thật; 30 câu hỏi có đáp án, đúng từ 80% |
| M3 Tìm kiếm tốt hơn | Câu tiếng Việt tìm được mã tiếng Anh | hit@5 từ 14/20 lên ít nhất 17/20 và kiểm lại trên bộ câu hỏi chưa dùng để chỉnh |
| M4 Sửa mã có kiểm soát | Agent đề xuất diff, chạy test, chờ duyệt | Không ghi ngoài worktree, không có mạng, hoàn tác được; qua bộ thử tấn công bằng chỉ dẫn giấu trong mã |
| M5 Tiếp việc từ agent khác | Nhận plan và phần bàn giao để làm tiếp | Tiếp đúng task trên các kịch bản có sẵn |
| M6 Trong trình soạn thảo | Trình soạn thảo gọi FLOW qua MCP | Chỉ đọc, một repo mỗi tiến trình, chạy được với ít nhất hai trình soạn thảo hoặc agent |

## Cổng M1

Đo khi trình soạn thảo và Docker đang mở.

| Phép đo | Ngưỡng |
|---|---|
| Prompt 8K, chưa có cache: token đầu | Dưới 15 giây |
| Lượt sau, dùng lại cache: token đầu | Dưới 3 giây |
| Tốc độ sinh | Trên 20 token/giây |
| Swap tăng thêm | Dưới 500 MB |
| Gọi công cụ đúng định dạng | 95% trên 50 lượt |

Ngưỡng cũ là prompt 16K dưới 20 giây, tức cần đọc trên 800 token/giây. Chip M5 bản thường được cộng đồng đo khoảng 720 token/giây với model 7B, nên ngưỡng đó dễ trượt vì lý do vật lý chứ không phải vì model kém. M6 chưa có số công khai. `bench` đo cả lượt đầu chưa có cache và lượt sau nối tiếp câu trả lời thật.

### Kết quả tạm, 2026-12-23

Qwen3.5 9B Q4_K_M, llama.cpp b13368, Apple M6 32 GB, context 34.000. Docker và Orca đang mở, nhưng có một trò chơi chạy cùng lúc và dùng GPU. Vì vậy hai số tốc độ trượt ngưỡng chưa đủ để kết luận, phải đo lại khi không có trò chơi.

| Phép đo | Kết quả | So với ngưỡng |
|---|---|---|
| Prompt 8K, chưa có cache: token đầu | 18,9 giây | Trượt, cần đo lại |
| Lượt sau, dùng lại cache: token đầu | 0,77 giây | Đạt |
| Tốc độ sinh | 11,4 token/giây | Trượt, cần đo lại |
| Swap tăng thêm | 0 MB | Đạt |
| Gọi công cụ đúng định dạng | 50 trên 50 | Đạt |

Phần gọi công cụ đo khi tắt chế độ suy nghĩ, mỗi yêu cầu một lượt. Có 46 trên 50 lượt chọn đúng công cụ và tham số; 4 lượt còn lại đọc tệp trước khi sửa. Chưa đo chuỗi nhiều bước.

Thứ tự đo:

1. Qwen3.5 9B Q4_K_M, 5,68 GB.
2. Qwen3.6 35B-A3B Q3_K_M, 16,6 GB, chỉ khi bản 9B trượt phần gọi công cụ.

Bản Q4 của 35B-A3B nặng 22 GB nên không để đủ chỗ cho môi trường phát triển.

Điều kiện an toàn của M4 nằm ở [tài liệu an toàn](../architecture/security.md).

## Giao diện

[Thiết kế](design.md) đã duyệt, mã bắt đầu sau khi M2 qua cổng: `flow-local ui` trên localhost trước (REQ-022), Desk sau (REQ-023). Trang giới thiệu (REQ-024) đi cùng lần giới thiệu rộng sau M2.

## Để sau

Code graph, fine-tune, nhiều model cùng lúc và lõi dùng chung cho sản phẩm khác. Mỗi thứ chờ một nhu cầu đo được.
