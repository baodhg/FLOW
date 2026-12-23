# ADR-0006: Commit đứng tên người dùng, squash vào main

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-010, REQ-011

## Bối cảnh

GitHub hiện người trong `Co-Authored-By:` thành đồng tác giả. Người dùng không muốn agent đứng cạnh tên mình.

## Quyết định

Agent ghi `Assisted-by: <tên agent>`. Mỗi chức năng một nhánh và một PR, squash vào `main`, tiêu đề lấy từ PR, thân trống, nhánh tự xoá.

## Hệ quả

Khi agent merge thì tự thêm lại dòng `Assisted-by`, vì thân mặc định trống. PR chồng nhau phải đổi đích sang `main` trước khi merge PR đầu.
