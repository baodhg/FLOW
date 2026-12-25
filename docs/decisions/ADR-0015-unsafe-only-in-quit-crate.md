# ADR-0015: Chỉ crate `quit` được dùng `unsafe`, để hỏi trước khi macOS thoát Desk

- Trạng thái: Đã chốt
- Ngày: 2026-12-25
- Yêu cầu: REQ-032

## Bối cảnh

Dock, đăng xuất, khởi động lại và tắt máy đều hỏi delegate của ứng dụng qua `applicationShouldTerminate`. Delegate của tao 0.38 không có hàm này, nên macOS thoát Desk luôn và agent đang chạy bị dừng mà không ai được hỏi. Thêm hàm đó vào delegate cần `unsafe`, trong khi cả workspace đặt `unsafe_code = "forbid"`, và `forbid` không cho nới từng chỗ trong một crate.

Đã cân nhắc:

- Bản vá tao ở PR #1442 của họ: chưa được duyệt, phải tải nguồn khác và tự theo bản mới.
- Chờ tao phát hành: không có ngày.
- Giữ nguyên giới hạn: trái điều kiện "đóng Desk thì hỏi" của REQ-032.

Người dùng chọn crate riêng ngày 2026-12-25.

## Quyết định

- `quit/` là crate duy nhất không theo luật lint chung của workspace. Mọi crate khác giữ `forbid`.
- Crate này chỉ làm một việc: gắn `applicationShouldTerminate` vào delegate đang có, đọc lý do thoát và chuyển câu trả lời cho AppKit. Nó không biết gì về agent, cửa sổ hay Tauri. Việc hỏi nằm ở `desk/src/window.rs`, là mã an toàn.
- `unsafe` chỉ dùng cho ba lời gọi: đổi kiểu con trỏ hàm, `class_addMethod`, và đọc lý do thoát từ Apple event. Thêm chỗ thứ tư thì phải sửa ADR này.
- Không thêm gói. Crate dùng `objc2`, `objc2-app-kit` và `objc2-foundation` đã có trong `Cargo.lock`, chỉ bật thêm hai feature `NSAppleEventDescriptor` và `NSAppleEventManager`.
- Thoát từ Dock được trả lời `Cancel` rồi hỏi như `⌘Q`. Đăng xuất, khởi động lại và tắt máy được trả lời `Later`: máy chờ, đồng ý thì đi tiếp, quay lại thì huỷ. Không còn agent chạy thì thoát ngay.
- Không gắn được thì Desk vẫn mở, ghi lỗi ra stderr và hiện hộp cảnh báo nêu nguyên nhân.

## Hệ quả

- Cách gắn dựa vào việc tao tự đặt delegate trước sự kiện `Ready`. Nâng tao hoặc Tauri thì phải thử lại thoát từ Dock khi có agent chạy.
- **Khi nào gỡ:** tao có `applicationShouldTerminate` và Tauri cho Desk hoãn câu trả lời. Khi đó `install` báo `AlreadyAnswered`, nên bản nâng cấp không âm thầm đè lên hàm của tao. Lúc ấy xoá `quit/`, chuyển sang API của Tauri và đổi trạng thái ADR này.
- **Cách kiểm:** `tests/docs.rs` báo lỗi khi crate khác bỏ luật chung hoặc khi `quit` có hơn ba khối `unsafe` trong mã chạy. `quit/tests/delegate.rs` gắn vào delegate thật của AppKit, thử từng câu trả lời và từng lỗi gắn. Test trong `quit/src/lib.rs` đọc lý do từ Apple event thật.
- Nếu một hộp hỏi của Desk đang mở thì macOS tự huỷ lần đăng xuất, không hỏi delegate. Người dùng trả lời hộp đó rồi đăng xuất lại.
