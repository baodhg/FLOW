# ADR-0006: Commit đứng tên người dùng, squash vào main

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-010, REQ-011

## Bối cảnh

GitHub hiện người trong `Co-Authored-By:` thành đồng tác giả. Người dùng không muốn agent đứng cạnh tên mình.

## Quyết định

Agent ghi `Assisted-by: <tên agent>`. Mỗi chức năng một nhánh và một PR, squash vào `main`, tiêu đề lấy từ PR, thân trống, nhánh tự xoá.

`main` chỉ đổi qua PR, áp dụng cho cả chủ dự án. Điều kiện merge, chốt ngày 2026-12-24:

- Các lệnh kiểm tra đã qua trên máy macOS trước khi đẩy.
- CI Ubuntu xanh. Đây là kiểm tra duy nhất GitHub bắt buộc.
- Không cần lượt duyệt. PR bật tự merge và tự vào `main` khi CI xanh.

CI macOS vẫn chạy nhưng không bắt buộc, vì GitHub có lúc không cấp được máy. Job macOS đỏ thì phải xem nguyên nhân; đỏ vì mã thì sửa ngay.

## Hệ quả

Khi agent merge thì tự thêm lại dòng `Assisted-by`, vì thân mặc định trống. PR chồng nhau phải đổi đích sang `main` trước khi merge PR đầu.
