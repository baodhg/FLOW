# ADR-0005: Đọc FLOW Harness qua CLI, không bắt buộc

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-013

## Bối cảnh

Harness đã có luật, plan và ghi nhớ của dự án. Đầu ra JSON của nó chưa có số phiên bản định dạng, và lệnh trả mã thoát 0 cả khi repo chưa khởi tạo.

## Quyết định

Gọi CLI của Harness, chỉ nhận phiên bản chính 1, kiểm tra khởi tạo trước khi gọi. Mỗi trạng thái không sẵn sàng có tên riêng.

Người dùng duyệt ngày 2026-12-26: Desk cũng gọi CLI này khi hỏi mã, theo điều kiện trong [security.md](../architecture/security.md).

## Hệ quả

Hai dự án phát hành độc lập. Harness đổi định dạng thì FLOW báo lỗi thay vì mất luật lặng lẽ.
