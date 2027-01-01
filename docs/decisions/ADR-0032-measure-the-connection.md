# ADR-0032: Đo kết nối internet khi người dùng bật

- Trạng thái: Đã chốt
- Ngày: 2027-01-01
- Yêu cầu: REQ-001, REQ-034

## Bối cảnh

Người dùng muốn bảng Mạng đủ số liệu như Stats, gồm trạng thái internet, độ trễ và lịch sử kết nối. Các số này chỉ có khi gửi gói tin ra ngoài máy, trong khi REQ-034 ghi không gọi mạng để đo.

## Quyết định

Ngày 2027-01-01, người dùng cho phép FLOW gọi ra ngoài để đo kết nối:

1. Có công tắc riêng trong Cài đặt, mục Cập nhật và mạng. Mặc định tắt. Rust đọc công tắc trước mỗi lần đo; tệp cài đặt hỏng thì báo lỗi và không gọi mạng.
2. Khi bật, chạy `/sbin/ping` gửi một gói tới `1.1.1.1` mỗi 10 giây trong lúc FLOW chạy, kể cả khi cửa sổ đã đóng, để có lịch sử liền mạch. Địa chỉ cố định trong mã, trang không đổi được.
3. Chỉ giữ 90 lần đo gần nhất trong bộ nhớ. Tắt công tắc thì xoá ngay, và bỏ kết quả của lần đang đo.
4. Không lấy IP công khai, vì phải hỏi thêm một dịch vụ bên ngoài.

## Hệ quả

FLOW có ba việc tự kết nối ra ngoài: kiểm tra bản mới theo [ADR-0018](ADR-0018-desk-update-check.md), đọc PR và CI theo [ADR-0027](ADR-0027-watch-pull-requests.md), và việc này. Cloudflare, bên giữ `1.1.1.1`, thấy IP và thời điểm. Gói tin không mang mã nguồn hay thông tin về máy.

Mạng chặn ICMP thì bảng ghi không phản hồi dù vẫn vào được web.
