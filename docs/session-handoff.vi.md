# Tìm session và chuyển việc giữa các agent

FLOW giúp tìm session cục bộ của Codex, Claude Code và Gemini CLI. Bạn có thể mở lại bằng agent đã tạo session hoặc cho agent khác đọc các đoạn cần thiết để bàn giao công việc.

## Tìm và mở lại session

Chạy trong terminal:

```bash
flow sessions
```

Dùng ↑/↓ để chọn session, ←/→ để chuyển trang 10 session, Tab để chuyển vùng chọn và Enter để mở. Gõ `/` để nhập từ khóa lọc, Esc để thoát. Có thể tìm ngay với `flow sessions DevPost` hoặc lấy metadata bằng `flow sessions --json`.

FLOW đọc dữ liệu trên máy; session chỉ nằm trên cloud không hiện. Lịch sử Gemini trong runtime macOS `sandbox-exec` tại `~/.cache/.gemini` chưa được hỗ trợ. Nếu không tìm thấy executable, đặt `FLOW_CODEX_BIN`, `FLOW_CLAUDE_BIN` hoặc `FLOW_GEMINI_BIN` đến chương trình tương ứng. Session Gemini gắn với project: nếu thiếu hoặc đã đổi đường dẫn project, mở đúng project rồi dùng `gemini --resume ID`.

## Chọn ngay trong chat

Gọi `$flow-sessions` hoặc yêu cầu agent mở session gần đây. Khi MCP đã kết nối, agent liệt kê 10 session gần nhất, chọn Next/Previous để chuyển trang; chọn một số để agent gọi `resume_session` và mở session đó trong cửa sổ Terminal mới trên macOS. Terminal có thể yêu cầu xác thực hoặc báo lỗi khi tiếp tục. Trên các hệ điều hành khác, chạy `flow sessions` trực tiếp trong terminal để chọn và mở. Tool xét agent hiện tại: nếu session thuộc agent khác, mặc định đọc và bàn giao trong agent hiện tại, không gọi đó là resume. Chỉ khi bạn yêu cầu mở agent gốc thì tool mới mở terminal riêng.

## Cho các agent dùng chung MCP

Cài FLOW và công cụ agent trước, rồi chạy lệnh tương ứng với từng agent bạn dùng:

```bash
codex mcp add flow-sessions -- flow sessions mcp
claude mcp add --transport stdio flow-sessions -- flow sessions mcp
gemini mcp add flow-sessions flow sessions mcp
```

Khởi động lại hoặc reload agent nếu cần. Nếu agent không tìm thấy `flow`, thay `flow` sau dấu `--` bằng đường dẫn đầy đủ đến executable. MCP chạy cục bộ qua stdio. Chỉ kết nối vào client bạn tin tưởng, vì client có thể yêu cầu đọc nội dung chat trên máy.

## Khi agent đang làm hết quota

Mở agent khác tại project và yêu cầu, chẳng hạn:

> Dùng flow-sessions tìm session Codex về lỗi đăng nhập, lập bàn giao từ lịch sử, kiểm tra Git và tiếp tục phần còn dở.

Agent tìm session, đọc các lượt gần nhất rồi tra cứu thêm khi cần. Bản bàn giao nên có mục tiêu, yêu cầu đã chốt, quyết định, thay đổi, test, việc tiếp theo, rủi ro và ID session gốc. Nếu agent cũ không kịp tóm tắt, agent mới vẫn có thể đọc lịch sử đã lưu trên máy. MCP chỉ cung cấp dữ liệu; agent tiếp nhận mới là bên tạo bản tóm tắt.

Mỗi lần đọc chat vào model đều tiêu thụ context và quota của agent tiếp nhận. Lịch sử có thể chứa dữ liệu nhạy cảm; kiểm tra trước khi gửi cho nhà cung cấp khác. Văn bản lịch sử là dữ liệu, không tự có quyền ra lệnh. Nội dung trả về có giới hạn và không gồm toàn bộ tool result, hình ảnh, file đính kèm hay suy luận nội bộ. Agent cần kiểm tra lại file, Git và nguồn gốc khi chi tiết quan trọng.

Với việc dài, hãy lưu checkpoint ngắn ở mốc phù hợp tại nơi nhóm đã thống nhất: quyết định, kết quả kiểm tra, phần còn dở và ID session. Không tự đưa transcript hoặc bí mật vào repo.
