---
name: flow-sessions
description: Dùng khi cần tìm và tiếp tục session Codex cục bộ của nhiều tài khoản khi người dùng đổi tài khoản, mất session trong danh sách hoặc muốn tìm session theo tên, thư mục hay ID.
---

# flow-sessions — tìm lại session Codex

Chạy `flow sessions` trong terminal để xem session cục bộ của mọi tài khoản. Gõ `/từ khóa` để tìm theo tên, thư mục hoặc ID; `n` và `p` chuyển trang; chọn số để chạy `codex resume <ID>`. Có thể mở sẵn bộ lọc bằng `flow sessions <từ khóa>` hoặc lấy metadata bằng `flow sessions --json`.

Lệnh đọc `CODEX_HOME` hoặc `~/.codex`, không sửa lịch sử. Chỉ có session lưu trên máy; session chỉ có trên cloud không xuất hiện. Session không có tên trong chỉ mục sẽ hiện `(unnamed)`. Nếu không tìm thấy Codex, đặt `FLOW_CODEX_BIN` tới tệp thực thi. Việc tiếp tục dùng tài khoản Codex đang đăng nhập. Không in toàn bộ lịch sử hoặc nội dung hội thoại vào chat.
