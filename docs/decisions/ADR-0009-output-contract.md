# ADR-0009: Một chuẩn đầu ra cho mọi lệnh

- Trạng thái: Đã chốt
- Ngày: 2026-12-24
- Yêu cầu: REQ-009, REQ-020, REQ-021

## Bối cảnh

Mỗi lệnh in một dạng JSON riêng, lỗi chỉ có chữ và chưa có log. Khi dùng `--json`, lỗi để stdout trống; `search` không cho biết tệp nào bị bỏ qua. FLOW chưa có máy chủ HTTP nên chưa có gì để mô tả bằng OpenAPI, và REQ-009 yêu cầu không có máy chủ nền.

## Quyết định

- Dùng chung một lớp bọc gồm dữ liệu hoặc lỗi, metadata và cảnh báo.
- Phân trang bằng con trỏ gắn với nội dung repo, không dùng số trang, vì tệp có thể đổi giữa hai lần gọi.
- Lõi trả lỗi có mã; chỉ CLI quyết định cách in.
- Sinh JSON Schema từ kiểu Rust. OpenAPI 3.1 dùng lại được các schema này nếu REQ-021 được duyệt.

## Hệ quả

Dạng `--json` hiện tại thay đổi không tương thích; chưa thấy bên nào dùng. Thêm thư viện `tracing`, `tracing-subscriber` (in log) và `schemars` (sinh schema). Lớp ghi nhận log của thư viện khác không được bật, nên log của thư viện HTTP không lọt ra.
