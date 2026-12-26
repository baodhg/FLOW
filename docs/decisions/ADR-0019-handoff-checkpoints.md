# ADR-0019: Giữ một bản bàn giao riêng cho mỗi nhiệm vụ

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-017

## Bối cảnh

Agent mới cần biết việc nào đang dở ngay cả khi phiên cũ đã đóng. Người dùng duyệt mở sớm riêng phần lưu của M5 trong khi M3 và M4 chưa qua cổng. Quyền ghi cài đặt theo [ADR-0013](ADR-0013-personal-settings-file.md) và quyền đọc phiên trong Desk theo [ADR-0016](ADR-0016-desk-agent-companions.md) vẫn giữ phạm vi cũ.

## Quyết định

CLI nhận bản JSON Handoff v1 do người dùng chọn qua stdin. Sau khi kiểm tra, CLI cho xem nội dung và yêu cầu xác nhận trên terminal trước khi tạo, thay hoặc xóa. Mỗi thư mục repo và mã nhiệm vụ có một bản mới nhất ở `~/.flow-local/handoffs`, ngoài repo. Thư mục riêng có quyền 0700, tệp 0600. Giữ đến khi thay hoặc xóa. Có thể xem lại và xuất v1 qua stdout.

Bản ghi chỉ mang tóm tắt, trạng thái và tham chiếu. Bằng chứng chỉ giữ hash và tham chiếu commit hoặc worktree. Không lưu diff, không tự nạp lịch sử, không gửi ra mạng, không chia sẻ qua MCP và không chạy agent hay lệnh trong bản ghi.

## Hệ quả

Người dùng cần xuất trước nếu muốn giữ bản cũ. Mất worktree có thể làm mất phần chưa commit. Trạng thái test do agent báo phải được kiểm lại. Việc tự tiếp quản, tích hợp Desk và quyền chạy worker vẫn theo các cổng riêng.

### Kiểm chứng bản v1 ngày 26/12/2026

Trong [ca hai repo trùng mã task](../../tests/handoff.rs), CLI lưu qua terminal và xuất lại hai bản ghi riêng. Khi bỏ cây phụ, nhánh còn trỏ đúng mã commit gốc nhưng commit đó không có tệp chưa được lưu. Trường `passed` vẫn xuất hiện nguyên văn vì đây là lời khai của phiên trước.

Khi nhận việc, đối chiếu repo, mã task, nhánh và toàn bộ mã commit trước khi dùng kết quả. Nếu tham chiếu là worktree đã mất, ghi nhận chưa xác minh và chạy lại kiểm tra trên cây đã phục hồi. Bài thử không chứng minh có thể phục hồi mã chưa commit hay một agent khác tiếp tục đúng nhiệm vụ.
