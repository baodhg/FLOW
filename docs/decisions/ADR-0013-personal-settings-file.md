# ADR-0013: Cài đặt cá nhân nằm trong một tệp ngoài repo

- Trạng thái: Đã chốt
- Ngày: 2026-12-24
- Yêu cầu: REQ-022, REQ-028, REQ-029

## Bối cảnh

Trình duyệt lưu dữ liệu riêng theo từng cổng, nên đổi cổng là mất cài đặt. CLI cũng không đọc được phần đó. Tới nay FLOW chưa ghi tệp nào.

## Quyết định

- FLOW được ghi đúng một tệp: `settings.json` trong thư mục cấu hình của người dùng, ngoài mọi repo. Không mở rộng quyền ghi cho việc khác.
- Tệp chỉ chứa mục khác mặc định. Khoá lạ và giá trị không dùng được thì giữ nguyên và nêu tên.
- Thứ tự ưu tiên: tham số dòng lệnh, rồi tệp cài đặt, rồi mặc định.
- Chỉ ghi khi người dùng đổi cài đặt. Ghi ra tệp tạm rồi đổi tên, để không để lại tệp dở. Tệp hỏng thì báo lỗi kèm vị trí, không ghi đè.
- FLOW không đọc cài đặt từ trong repo, vì repo là dữ liệu không tin cậy.

Đã cân nhắc lưu trong trình duyệt: không phải ghi tệp, nhưng mất khi đổi cổng và CLI không dùng được.

## Hệ quả

API của giao diện có thêm một đường ghi, chỉ cho cài đặt. Đường này phải đạt mọi điều kiện ở [tài liệu an toàn](../architecture/security.md). Mục trỏ tới chương trình sẽ được chạy và mục đổi mức chia sẻ là nhạy cảm nhất; cách xác nhận hai mục này cần chốt trước khi viết mã.
