# ADR-0025: M4 là agent dùng model tại máy chạy trong Desk, có sandbox

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-016, REQ-032, REQ-001

## Bối cảnh

Lộ trình cũ định nghĩa M4 là vòng lặp sửa mã do FLOW tự viết. Trong khi đó, Desk đã chạy được agent trên mây sửa mã trong worktree riêng qua adapter, nhưng agent có toàn quyền như người dùng. Nhiều agent CLI có sẵn đã nói chuyện được với `llama-server` qua endpoint tương thích OpenAI và nhận server MCP. Claude Code và Codex CLI đều dùng Seatbelt trên macOS. Tuy nhiên sandbox của Claude Code tắt mặc định, còn giới hạn mạng của Codex không có tác dụng trên macOS. Tự viết thêm một vòng lặp sửa mã nữa đi ngược kim chỉ nam "agent thay được, ngữ cảnh dự án thì giữ".

## Quyết định

Ngày 26/12/2026, người dùng chốt đổi M4 thành hai phần:

1. Desk chạy được agent CLI dùng model tại máy qua adapter, như mọi agent khác. Model nằm ở địa chỉ loopback, còn ngữ cảnh dự án lấy qua FLOW MCP. FLOW không tự viết vòng lặp sửa mã. Adapter đầu tiên nhắm opencode. Tải hoặc cài chương trình đó cần người dùng duyệt riêng.
2. Desk đặt mọi agent nó khởi chạy vào sandbox Seatbelt của macOS. Agent chỉ được ghi trong worktree của phiên và các thư mục trạng thái mà adapter khai báo. Agent dùng model tại máy chỉ được kết nối loopback. Agent trên mây vẫn được ra mạng để tới nhà cung cấp, và Desk ghi rõ điều đó theo ADR-0014. Nếu không dựng được sandbox, Desk không chạy agent và báo nguyên nhân.

Người dùng duyệt diff trước khi áp vào nhánh. Desk không tự commit, push hay merge.

### Quyền OpenCode khi có cấu hình cá nhân

Người dùng chốt chặn khởi chạy khi cấu hình cá nhân có thể ghi đè quyền của Desk. Thử với OpenCode 2.5.1 cho thấy quyền sửa của agent build trong tệp cá nhân có thể thắng mức Hỏi từng lần. Ép quyền theo chiều ngược lại cũng có thể làm mất một lệnh cấm của người dùng.

Desk giữ Seatbelt, báo nguồn có thể gây xung đột và dừng cả khi mở mới lẫn tiếp tục phiên. Desk không sửa tệp cá nhân, không tự đổi hồ sơ và không ghi đè quyền cấm để chạy tiếp. Cách kiểm tra và giới hạn nằm trong [tài liệu an toàn](../architecture/security.md).

### Nơi agent không đọc được

Ngày 2027-01-01, người dùng chốt: agent không đọc được một danh sách nơi trong thư mục nhà, và người dùng sửa được danh sách đó. Áp dụng cho mọi agent, không riêng agent trên mây, vì hai loại dùng chung một cách dựng sandbox.

Mặc định đóng khoá SSH, khoá của AWS, Azure, Google Cloud, Kubernetes, GnuPG và Docker, `.netrc`, `.git-credentials`, cùng hồ sơ và cookie của trình duyệt. Trong `~/.ssh`, agent vẫn đọc được `config`, `known_hosts` và khoá công khai, để Git qua SSH còn chạy được bằng `ssh-agent`.

Thêm một nơi thì lưu ngay. Cho agent đọc lại một nơi thì phải đồng ý trong hộp xác nhận của hệ điều hành. Thay đổi áp dụng cho phiên mở sau đó.

Các việc sẽ hỏng cho tới khi người dùng mở lại nơi tương ứng:

- Git qua SSH hoặc ký commit bằng khoá SSH khi khoá chưa nạp vào `ssh-agent`.
- Ký commit bằng GnuPG.
- `aws`, `az`, `gcloud` và `kubectl`. `docker` còn chạy nhưng mất đăng nhập và context đã chọn.
- Công cụ điều khiển trình duyệt bằng hồ sơ thật của người dùng.

Danh sách không thay cho việc xem agent làm gì: agent vẫn đọc được mọi nơi khác, vẫn nhờ được `ssh-agent` ký, và vẫn dùng được keychain đăng nhập như trước.

## Hệ quả

`sandbox-exec` đã bị Apple đánh dấu lỗi thời nhưng cơ chế Seatbelt vẫn được Codex, Claude Code và các trình bọc khác dùng. Nếu Apple gỡ công cụ này thì phải tìm lại cách khác. Cần thử xem sandbox riêng của từng CLI có chạy được bên trong sandbox của Desk không. Nếu không chạy được, ghi rõ lớp nào còn hiệu lực. Trên macOS, Seatbelt chỉ chặn hoặc mở mạng, không lọc được theo tên miền, nên agent trên mây vẫn ra được mọi địa chỉ. Cổng M4 đo trên bộ việc nhỏ có test và bộ thử chỉ dẫn độc trong mã, xem [lộ trình](../product/roadmap.md). Ngưỡng 6/10 do agent đề xuất và sẽ xem lại sau lần đo đầu tiên.
