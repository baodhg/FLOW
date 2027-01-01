# ADR-0016: Desk đọc và ghi quanh agent theo lệnh người dùng

- Trạng thái: Đã chốt
- Ngày: 2026-12-25
- Yêu cầu: REQ-035, REQ-036, REQ-037, REQ-038, REQ-039, REQ-040, REQ-041

## Bối cảnh

Người dùng xem 5 bản thử làm theo Orca và duyệt làm thật toàn bộ ngày 2026-12-25: hook trạng thái agent, hộp tin, lịch sử phiên, lệnh cài đặt worktree và server MCP dùng chung. Cùng ngày người dùng duyệt thư mục không git và menu chuột phải. Các việc này cần quyền mà [ADR-0014](ADR-0014-tauri-desk-workspace.md) chưa nêu: ghi tệp cấu hình của agent, đọc bản ghi phiên của agent, chạy lệnh lấy từ repo, chạy server MCP và kết nối tới server MCP người dùng thêm.

## Quyết định

Mọi quyền dưới đây chỉ có trong Desk, chỉ chạy khi người dùng bật hoặc bấm, và mỗi lần ghi hay chạy đều hiện ra cho người dùng thấy.

- **Hook trạng thái.** Bật công tắc thì Desk thêm hook vào `~/.claude/settings.json` hoặc `~/.codex/hooks.json`, giữ bản sao lưu trước khi sửa và chỉ gỡ đúng mục mình thêm. Bản Codex CLI trên máy được kiểm ngày 2026-12-25 là 0.173.0 và nhận cấu hình hook ở `~/.codex/hooks.json`. Hook ghi một dòng JSON vào tệp trạng thái trong thư mục dữ liệu của Desk, quyền 0600. Hook không gọi mạng và không mở cổng. Agent chạy ngoài Desk thì hook không làm gì. Ngày 2026-12-29 người dùng chốt: khi agent đang bật dùng thư mục cấu hình khác qua `CLAUDE_CONFIG_DIR` hoặc `CODEX_HOME`, công tắc áp dụng cho đúng tệp hook trong thư mục đó, với cùng cách sao lưu và gỡ. Cài đặt liệt kê mọi tệp sẽ ghi trước khi bấm. Cùng ngày người dùng duyệt chạy `claude --version` của các agent Claude đang bật khi mở mục Agent trong Cài đặt hoặc bấm công tắc, và chỉ thêm hook `Interrupt` khi Claude từ 2.1.335.
- **Thay đổi tệp từ Claude Code.** Ngày 2026-12-27 người dùng duyệt kênh Unix nội bộ riêng cho từng phiên Desk khi hook đã bật. Chỉ chuyển các trường cần để kiểm tra `Edit` và `Write` trong worktree của phiên. Nội dung chỉ ở bộ nhớ, không ghi vào tệp hook. Tắt hook trong Desk đóng các kênh Claude. Bật lại có hiệu lực với phiên mới. Quyết định này giữ nguyên sandbox và quyền kết nối mạng.
- **Tác giả từng dòng sau squash và cherry-pick.** Ngày 2027-01-01 người dùng duyệt giữ tác giả từng dòng khi nhánh vào nhánh nhận bằng squash hoặc cherry-pick. Hai commit là cùng một thay đổi khi bản vá giống hệt nhau, kể cả dòng ngữ cảnh, và tác giả khớp. Xung đột đã sửa tay, bản vá khác một dòng, hay dòng trùng do người khác viết thì để là chưa rõ. GitHub đổi cả tên lẫn email của tác giả trong commit squash thì cũng để là chưa rõ. Dữ liệu vẫn chỉ ở bộ nhớ.
- **Hộp tin.** Dựng từ trạng thái agent mà Desk đã có. Lưu tối đa 200 mục trong thư mục dữ liệu, quyền 0600. Đợt đầu chỉ báo trong cửa sổ Desk, chưa dùng thông báo hệ thống.
- **Lịch sử phiên.** Chỉ đọc `~/.claude/projects` và `~/.codex/sessions` khi người dùng mở mục Lịch sử. Không dựng chỉ mục trên đĩa, không gửi đi đâu, không đưa vào MCP; điều cấm ở ADR-0012 vẫn giữ. Tệp không đọc được thì đếm và nêu lý do. Nội dung giống bí mật bị che như ở tìm mã. Tiếp tục phiên là mở agent mới bằng lệnh tiếp tục của chính agent đó.
- **Cài đặt worktree.** Cấu hình nằm trong cài đặt cá nhân (ADR-0013) hoặc tệp `flow.worktree.toml` ở gốc repo. Lệnh lấy từ repo phải được duyệt lần đầu; Desk lưu hash lệnh đã duyệt, lệnh đổi thì hỏi lại. Lệnh chạy trong terminal riêng của worktree mới, người dùng thấy toàn bộ đầu ra. Tệp chép không ghi đè tệp đã có; thư mục dùng chung là liên kết.
- **Server MCP dùng chung.** Danh sách và giá trị bí mật nằm trong tệp cài đặt cá nhân, quyền 0600, giao diện luôn che. Desk truyền server cho agent bằng cờ khi khởi chạy, không sửa tệp cấu hình của agent. Chỉ khi người dùng bấm "Chuyển về FLOW" thì Desk mới gỡ mục đó khỏi cấu hình agent, có bản sao lưu. Desk chỉ chạy server hoặc kết nối tới URL của server khi người dùng thêm hoặc bấm kiểm lại. Đăng nhập OAuth để đợt sau. Server mới bật cho mọi agent và các repo đang mở; repo thêm sau mặc định tắt.
- **Thư mục không git.** Mở được thư mục không có `.git`. Agent chạy tại chỗ, không tạo bản sao. Danh sách tệp đổi lấy theo thời gian sửa từ lúc phiên bắt đầu; tệp ẩn, giống bí mật hay quá giới hạn bị đếm. Chạy `git init` thì thư mục tự thành repo.
- **Menu chuột phải.** Chỉ gọi các thao tác đã có ở chỗ khác trong Desk.

## Hệ quả

- Bất biến "FLOW không tự gửi dữ liệu ra ngoài máy" giữ nguyên: kết nối tới server MCP là việc người dùng chọn, như agent trên mây ở ADR-0014, và mỗi server ghi rõ gửi dữ liệu tới đâu.
- Mỗi phần phải đạt [điều kiện cho Desk](../architecture/security.md) và có test cho đường ghi, đường chạy lệnh và đường lỗi.
- Đăng nhập OAuth cho MCP và thông báo hệ thống cần quyết định riêng trước khi làm.
