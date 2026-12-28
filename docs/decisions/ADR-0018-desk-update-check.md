# ADR-0018: Desk kiểm tra bản mới

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-001, REQ-043, REQ-045
- Bổ sung [ADR-0014](ADR-0014-tauri-desk-workspace.md)

## Bối cảnh

Người dùng duyệt ngày 2026-12-26 cho Desk tự kiểm tra bản mới như Orca, mặc định bật và tắt được. Đây là ngoại lệ đầu tiên cho việc FLOW tự kết nối ra ngoài; ngoại lệ thứ hai ở [ADR-0027](ADR-0027-watch-pull-requests.md). GitHub thấy địa chỉ IP và giờ kiểm tra. Lỗi mạng không được cản công việc tại máy.

## Quyết định

- Khi mở cửa sổ chính, Desk đọc công tắc cá nhân theo ADR-0013. Khoá `update_checks` chỉ lưu khi tắt trong `settings.json` quyền `0600`. Cài đặt hỏng thì nêu lỗi và không kiểm. Tắt là dừng lịch, huỷ lần đang kiểm và không tạo tiến trình kiểm mới. Khác Orca, FLOW không có kênh phụ nudge hay yêu cầu lấy cờ tính năng.
- Khi bật, kiểm ngay rồi mỗi 24 giờ trong lúc cửa sổ chính còn mở. Người dùng cũng có thể bấm **Kiểm tra ngay**. Cài đặt hiển thị số hiện tại, kết quả, tuổi lần kiểm và nguyên nhân lỗi.
- Rust chạy `/usr/bin/curl` để gửi đúng một HEAD tới `https://github.com/baodhg/FLOW/releases/latest`. Chỉ HTTPS, không proxy, không đọc cấu hình curl, không theo chuyển hướng, tối đa 10 giây và 64 KiB đầu ra chuẩn. Dùng User-Agent cố định `FLOW-Desk`, bỏ Accept mặc định, không cookie, không gửi phiên bản, hệ điều hành, mã máy hay mã nguồn.
- HTTP 404, hoặc chuyển hướng về đúng `https://github.com/baodhg/FLOW/releases` như GitHub trả khi repo chưa có Release (đo ngày 2026-12-26), nghĩa là chưa có bản phát hành. Với phản hồi chuyển hướng, chỉ đọc một `Location` đúng dạng `https://github.com/baodhg/FLOW/releases/tag/vX.Y.Z`. So từng phần bằng số với phiên bản lúc dựng theo [ADR-0017](ADR-0017-versioning-and-releases.md). Bỏ qua bản thử `-rc.N` khi báo bản mới. Sai host, sai đường dẫn, số không hợp lệ hay lỗi mạng đều có lý do.
- Chỉ cửa sổ chính có bốn lệnh `read_update_settings`, `set_update_checks`, `check_for_updates` và `open_release`. Hộp tin giữ một mục bản mới trong bộ nhớ. Cùng bản giữ trạng thái đã đọc. Không gửi thông báo hệ thống.
- Người dùng duyệt riêng ngày 2026-12-26 cho `open_release`. Khi bấm mục bản mới, Rust tự dựng URL trang tag từ bản ổn định mới hơn đã kiểm, truyền làm một đối số riêng cho `/usr/bin/open`, không qua shell. Lệnh từ chối mọi tham số từ trang. Chưa có bản mới đã kiểm thì báo lỗi và không chạy gì. Không mở được trình duyệt thì trả nguyên nhân.

## Hệ quả

Không tải gói, không tự cài, không thêm plugin và không nới quyền mạng của webview. Sau khi người dùng bấm, trình duyệt hệ thống tự tải trang Release theo cài đặt riêng. Không có mạng vẫn dùng được Desk. Khi đóng cửa sổ, lịch kiểm dừng và mục bản mới hết hiệu lực. Việc cài bản có chữ ký trong ứng dụng cần quyết định riêng ở REQ-044.
