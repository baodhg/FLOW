# ADR-0027: Desk tự đọc PR và CI của nhánh đang xem

- Trạng thái: Đã chốt
- Ngày: 2026-12-29
- Yêu cầu: REQ-001, REQ-049

## Bối cảnh

Theo [ADR-0026](ADR-0026-git-actions-on-click.md), Desk chỉ đọc PR khi người dùng mở hộp Pull request. Sau khi push, người dùng phải mở hộp và bấm đọc lại nhiều lần mới biết CI đã xong. Trang GitHub hiện ngay trạng thái cạnh PR và cạnh từng commit.

## Quyết định

Ngày 29/12/2026, người dùng cho phép Desk tự đọc PR và CI từ GitHub, bật sẵn và tắt được:

1. Chỉ đọc. Tạo PR, merge, push và các việc ghi khác vẫn theo ADR-0026: người dùng bấm từng việc.
2. Chỉ đọc nhánh đang xem khi nhánh đó đã có trên remote, và chỉ hỏi CI của commit đã push. Chỉ hỏi github.com; máy chủ khác vẫn đọc được khi người dùng mở hộp Pull request.
3. Chỉ đọc khi cửa sổ Desk đang hiện. Còn check đang chạy thì đọc lại sau 30 giây, 60 giây, rồi mỗi 120 giây. Xong thì ngừng. Mở lại cửa sổ sau hơn 120 giây thì đọc lại một lần. Nhánh đã đẩy hết commit mà chưa thấy PR của commit đó thì hỏi lại tối đa ba lần cho mỗi commit mới, cùng nhịp 30, 60, 120 giây; nhánh chính không hỏi lại. Người dùng duyệt phần này cùng ngày, để PR do agent vừa tạo tự hiện.
4. Đọc lỗi thì hiện "—" kèm nguyên nhân khi rê chuột, giữ bản đọc được trước đó và không thử lại liên tục.
5. Công tắc nằm trong Cài đặt, mục Cập nhật và GitHub. Rust đọc công tắc trước mỗi lần gọi, nên trang không bỏ qua được. Tệp cài đặt hỏng thì trả lỗi và không gọi mạng.

## Hệ quả

FLOW có hai việc tự kết nối ra ngoài: kiểm tra bản mới theo [ADR-0018](ADR-0018-desk-update-check.md) và việc này. GitHub thấy tên repo, tên nhánh, mã commit đã push, giờ đọc, IP và tài khoản `gh` của người dùng.

Chưa cài hoặc chưa đăng nhập `gh` thì không đọc được. Các việc tại máy không bị ảnh hưởng.
