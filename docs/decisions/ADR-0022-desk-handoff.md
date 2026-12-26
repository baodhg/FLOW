# ADR-0022: Giao việc thủ công từ bản bàn giao trong Desk

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-017, REQ-047

## Bối cảnh

Người dùng duyệt P4 v3 và Motion mini ngày 26/12/2026. Phạm vi mở sớm của M5 chỉ gồm việc xem checkpoint thật và giao việc giữa các phiên Claude và Codex đang mở. [ADR-0019](ADR-0019-handoff-checkpoints.md) vẫn quy định cách lưu, thay và xóa checkpoint.

## Quyết định

Từ tab phiên Git, người dùng mở Bàn giao và chọn nhiệm vụ của repo gốc. Desk chỉ đọc qua hai IPC giới hạn ở cửa sổ chính. Dùng liên kết Git đã kiểm để tìm cây gốc trong thư mục đang mở và nhánh đích duy nhất trong phạm vi Desk. Nhãn do agent ghi không dùng làm đường dẫn. Nếu sai nhánh, chỉ cho mở đúng worktree khi còn xác định được cây đó.

Dùng hộp Giao việc của REQ-047. Người dùng chọn thủ công một phiên khác cùng cây và nhánh đã cài, bật và nhận được đầu vào. Hiện rõ tên, mã phiên và nhà cung cấp. Mọi nội dung từ checkpoint, kể cả bước tiếp theo, là dữ liệu trong khối trích dẫn. Kết quả kiểm chứng ghi là Agent báo. Người dùng xem nguyên văn, có thể bỏ ngữ cảnh, sửa yêu cầu, hủy hoặc gửi. Nêu phần loại ra, gồm cả những gì người lập checkpoint đã báo bỏ qua.

Đọc lại bản ghi, nhánh đích, cấu hình và các phiên trước khi gửi. Nếu không còn khớp thì yêu cầu xem lại. Chỉ dùng đường gửi văn bản vào terminal của phiên đã mở. Sau khi lõi xác nhận cả dán và gửi Enter mới chạy hiệu ứng chuyển và hiện biên nhận. Biên nhận chỉ xác nhận gửi vào terminal. Khi lỗi phải nêu nguyên nhân, không tự gửi lại. Người dùng có thể giảm chuyển động.

Dùng `motion/mini` từ gói `motion` 15.0.3 (MIT) cho chuyển động một lượt. Thư viện được đóng gói cục bộ, không tải tài nguyên từ mạng. Trước khi gộp, thử một lượt thật mỗi chiều với repo tạm và phiên đã đăng nhập do người dùng duyệt.

## Hệ quả

Agent trên mây có thể chuyển nội dung được giao cho nhà cung cấp. Người dùng phải rà bản xem trước. Mã nhiệm vụ và các nhãn không chứng minh danh tính người viết. Kiểm tra lại và ghi terminal là hai thao tác riêng, không khóa Git hoặc tiến trình khác.

Desk không thay đổi checkpoint, tự khởi chạy phiên, tự tiếp quản, tự nạp lịch sử hay diff, hoặc mở rộng MCP. Không thêm quyền ghi tệp, chạy lệnh hoặc kết nối. Các cổng M3, M4 và phần còn lại của M5 giữ nguyên.
