# ADR-0020: FLOW MCP đọc đúng worktree của phiên

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-018, REQ-026, REQ-039, REQ-046
- Bổ sung [ADR-0012](ADR-0012-mcp-stdio.md) và [ADR-0016](ADR-0016-desk-agent-companions.md)

## Bối cảnh

Mặc định mỗi agent trong Desk chạy ở worktree riêng. Theo ADR-0012, FLOW MCP trỏ cố định tới một thư mục và mỗi thư mục có quyền riêng. Phép thử ngày 2026-12-26 cho thấy agent ở worktree B với `--repo` trỏ tới A nhận mã của A mà không có cảnh báo. Trỏ sang B thì bị từ chối cho tới khi B được cấp quyền.

Ngày 2026-12-26, người dùng đồng ý hướng cho FLOW MCP tự theo worktree của phiên với các giới hạn dưới đây. Hiện cảnh báo thay cho cách này bị loại, vì mỗi worktree mới đều sẽ bị báo.

## Quyết định

**Desk chọn thư mục.** FLOW MCP là một mục có sẵn trong danh sách server của Desk. Khi mở hoặc tiếp tục phiên, Desk tự ghép lệnh với đúng worktree của phiên. Desk không suy ra mục này từ lệnh người dùng dán và không sửa server khác. Mỗi tiến trình vẫn cố định một thư mục từ lúc mở tới lúc thoát.

**Worktree dùng quyền của repo gốc.** Lời cấp quyền phải nói rõ có áp dụng cho worktree trong thư mục worktree của Desk. Quyền đã cấp trước đây không tự mở rộng, người dùng phải xác nhận lại một lần. Áp dụng khi đủ các điều kiện sau:

- Worktree nằm trong thư mục worktree người dùng đã chọn cho Desk.
- Git xác nhận hai chiều: worktree trỏ về repo gốc và repo gốc có ghi worktree đó. So đường dẫn thật, thiết bị và inode, không tin tên thư mục hay liên kết tượng trưng.
- Repo gốc đang ở mức tiêu chuẩn hoặc mở rộng. Mức Local Only cần khoá riêng nên không áp dụng.

**Không chép quyền.** Tiến trình đọc quyền của repo gốc trước mỗi lần trả, dùng đúng mức đó và không cao hơn. Thu hồi ở repo gốc thì mọi worktree bị từ chối từ lần trả kế tiếp. Worktree bị xoá, chuyển chỗ hoặc thay bằng thư mục khác cũng bị từ chối.

**Trường hợp còn lại.** Worktree nằm ngoài thư mục đó và client chạy ngoài Desk vẫn cần quyền riêng. Không đủ điều kiện thì FLOW MCP từ chối và nêu lý do. Không tự chuyển sang đọc repo gốc.

## Hệ quả

- Agent nhận mã của worktree đang sửa, gồm thay đổi chưa commit. Bộ lọc bí mật và giới hạn dữ liệu theo mức quyền giữ nguyên.
- Agent chạy trong Desk vốn đọc được worktree của nó, nên cách này không mở thêm vùng tệp cho agent. Kết quả vẫn có thể được agent chuyển lên mây theo mức quyền đã cấp.
- Vị trí trong thư mục worktree được Desk kiểm khi mở phiên. FLOW MCP tự kiểm liên kết Git và quyền. Chương trình chạy cùng tài khoản hệ điều hành có thể tự gọi FLOW MCP với cùng tham số. Đây là giới hạn đã có của quyền MCP, không phải ranh giới chống chương trình độc hại.
- Bỏ nhãn và cảnh báo khác worktree trong bản thử giao diện. Cài đặt MCP cần cho thấy quyền có áp dụng cho worktree hay không.

**Nhận biết worktree của Desk.** Hiện Desk chỉ nhớ worktree do mình tạo trong lúc đang chạy. Người dùng chốt ngày 2026-12-26: worktree nằm trong thư mục worktree đã chọn và được Git xác nhận hai chiều thì được coi là của Desk. Không thêm tệp mới. Worktree tự tạo bằng tay trong thư mục đó cũng dùng quyền của repo gốc. Cách lưu danh sách worktree đã tạo bị loại vì thêm một đường ghi và có thể lệch với Git.

**Điều kiện nhận**

- Hai worktree cùng repo có cùng tên hàm nhưng nội dung khác nhau: mỗi phiên chỉ nhận mã của mình, kể cả thay đổi chưa commit.
- Từ chối khi thư mục lạ giả làm worktree, liên kết Git chỉ có một chiều, liên kết tượng trưng trỏ ra ngoài, hoặc worktree bị thay sau khi mở tiến trình.
- Từ chối khi quyền cũ chưa được xác nhận lại hoặc repo gốc ở mức Local Only.
- Thu hồi hay hạ quyền ở repo gốc khi đang chạy có hiệu lực từ lần trả kế tiếp, kể cả khi phân trang.
- Lệnh và cấu hình của server khác không đổi. Thử với cả Claude và Codex.
- Chưa bắt đầu viết mã cho tới khi phần MCP của mốc M2.5 đã vào `main`.
