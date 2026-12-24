# ADR-0010: Giao diện chạy trên localhost trước, Desk bọc lại sau

- Trạng thái: Đã thay thế một phần
- Thay bởi: [ADR-0014](ADR-0014-tauri-desk-workspace.md) cho phần Desk; phần localhost vẫn áp dụng
- Ngày: 2026-12-24
- Yêu cầu: REQ-007, REQ-009, REQ-021, REQ-022, REQ-023, REQ-024

## Bối cảnh

Người dùng muốn có Desk và bản web, và muốn mở được bằng localhost khi không dùng Desk. REQ-009 không cho máy chủ nền. REQ-007 loại TypeScript khỏi lõi nhưng chưa nói về giao diện. Các thư viện giao diện người dùng chọn làm mẫu đều viết cho React.

## Quyết định

- Một giao diện React, hai cách mở. `flow-local ui` làm trước; Desk dùng Tauri bọc lại cùng giao diện, làm sau.
- Máy chủ chỉ sống trong lúc lệnh chạy, dừng lệnh là tắt. Không có tiến trình nền, nên vẫn đúng REQ-009.
- Tệp giao diện đã biên dịch, gồm cả font, nằm trong binary. Người dùng không cần Node.
- TypeScript chỉ ở giao diện. Tìm kiếm, ghép ngữ cảnh, đọc tệp và gọi model vẫn ở lõi Rust.
- API dùng lại lớp bọc của ADR-0009 và phải đạt các điều kiện ở tài liệu an toàn trước khi phát hành.
- Trang giới thiệu là trang tĩnh tách riêng, không gọi vào máy người xem. GSAP chỉ dùng ở đây.
- Bắt đầu viết mã sau khi M2 qua cổng.

Đã cân nhắc SwiftUI: kính thật của macOS, nhưng chỉ chạy trên máy Mac và phải viết giao diện thứ hai cho trình duyệt.

## Hệ quả

Người đóng góp vào giao diện cần Node để biên dịch; người chỉ sửa lõi thì không. Trình duyệt trở thành bề mặt tấn công mới. GSAP miễn phí nhưng dùng giấy phép riêng, không phải mã nguồn mở, nên không đưa vào binary. Mã chép từ thư viện khác phải có giấy phép hợp với `MIT OR Apache-2.0`.
