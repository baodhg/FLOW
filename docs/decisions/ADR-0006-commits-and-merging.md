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

Ngày 2026-12-31, sau khi xem số liệu dưới đây, người dùng chốt giữ nguyên chính sách này ([#351](https://github.com/baodhg/FLOW/issues/351)). Trong 100 lượt CI gần nhất lúc đó:

| Kết quả job macOS | Số lượt | Ghi chú |
|---|---:|---|
| Đạt | 54 | Trung vị 13 phút kể cả thời gian chờ máy, lâu nhất 58 phút |
| Bị huỷ, chưa chạy bước nào | 35 | GitHub không cấp máy |
| Đỏ | 11 | Đều ở `cargo test`, do 6 test phụ thuộc thời gian; lượt đỏ cuối ngày 2026-12-30 |

- Điều bảo vệ Desk là lượt chạy đủ lệnh trên máy macOS trước khi đẩy, không phải ruleset. GitHub không tự chặn một PR có job macOS đỏ. Người dùng chấp nhận giới hạn này.
- Không chờ job macOS để merge. Job bị huỷ khi chưa chạy bước nào không phải là lỗi và không cần chạy lại.
- Người đóng góp không có máy Mac thì ghi rõ trong PR; người bảo trì chạy các lệnh đó trên máy Mac trước khi merge.
- Xét lại nếu một lỗi Desk vào `main` mà lượt chạy trên máy không thấy còn job macOS đã báo đỏ, hoặc khi GitHub cấp máy ổn định. Đã cân nhắc hai cách khác: bắt job macOS phải xanh, khiến khoảng một phần ba số PR bị kẹt; hoặc chỉ chặn khi job đỏ, khiến mỗi PR chờ thêm khoảng 13 phút.

Ngoại lệ một lần cho nhánh `feat/agent-workflow`, người dùng chốt ngày 2026-12-26: được đẩy từ Windows và tạo PR trước khi kiểm trên máy Mac. PR này chỉ squash vào `main` sau khi cả job Ubuntu và job macOS trên đúng bản mã của PR đều đạt. Ngoại lệ này không thay đổi điều kiện của các nhánh khác.

## Hệ quả

Khi agent merge thì tự thêm lại dòng `Assisted-by`, vì thân mặc định trống. PR chồng nhau phải đổi đích sang `main` trước khi merge PR đầu.
