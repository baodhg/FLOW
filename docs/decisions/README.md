# Sổ quyết định

`Đã chốt` là người dùng đã quyết. `Đang áp dụng, chờ duyệt` là agent chọn để đi tiếp, người dùng đổi được. `Đề xuất, chờ duyệt` là chưa có trong mã.

| Mã | Quyết định | Trạng thái |
|---|---|---|
| [ADR-0001](ADR-0001-name-and-repositories.md) | Tên FLOW và hai repo tách biệt | Đã chốt |
| [ADR-0002](ADR-0002-rust-single-binary.md) | Một binary Rust, chưa có Python | Đã chốt |
| [ADR-0003](ADR-0003-keyword-search-first.md) | Tìm bằng từ khoá trước, chưa có index trên đĩa | Đã chốt |
| [ADR-0004](ADR-0004-llama-server-on-loopback.md) | llama-server là runtime đầu tiên, chỉ trên loopback | Đã chốt |
| [ADR-0005](ADR-0005-harness-through-cli.md) | Đọc FLOW Harness qua CLI, không bắt buộc | Đã chốt |
| [ADR-0006](ADR-0006-commits-and-merging.md) | Commit đứng tên người dùng, squash vào main | Đã chốt |
| [ADR-0007](ADR-0007-measured-milestones.md) | Mỗi mốc có cổng đo | Đã chốt |
| [ADR-0008](ADR-0008-open-source.md) | Mở mã nguồn theo hai bước, `MIT OR Apache-2.0` | Đã chốt |
| [ADR-0009](ADR-0009-output-contract.md) | Một chuẩn đầu ra cho mọi lệnh | Đã chốt |
| [ADR-0010](ADR-0010-browser-ui-before-desktop.md) | Giao diện trên localhost trước, Desk bọc lại sau | Đã thay thế một phần |
| [ADR-0011](ADR-0011-citations-from-quotes.md) | Model chọn dòng, FLOW lấy nguyên văn | Đã chốt |
| [ADR-0012](ADR-0012-mcp-stdio.md) | Công cụ chỉ đọc qua MCP stdio | Đã chốt |
| [ADR-0013](ADR-0013-personal-settings-file.md) | Cài đặt cá nhân nằm trong một tệp ngoài repo | Đã chốt |
| [ADR-0014](ADR-0014-tauri-desk-workspace.md) | Desk dùng Tauri, mở mốc không gian làm việc song song M2 | Đã thay thế một phần |
| [ADR-0015](ADR-0015-unsafe-only-in-quit-crate.md) | Chỉ crate `quit` được dùng `unsafe`, để hỏi trước khi macOS thoát Desk | Đã chốt |
| [ADR-0016](ADR-0016-desk-agent-companions.md) | Desk đọc và ghi quanh agent theo lệnh người dùng | Đã chốt |
| [ADR-0017](ADR-0017-versioning-and-releases.md) | Đánh số phiên bản và phát hành | Đã chốt |
| [ADR-0018](ADR-0018-desk-update-check.md) | Desk kiểm tra bản mới | Đã chốt |
| [ADR-0019](ADR-0019-handoff-checkpoints.md) | Giữ một bản bàn giao riêng cho mỗi nhiệm vụ | Đã chốt |
| [ADR-0020](ADR-0020-mcp-follows-session-worktree.md) | FLOW MCP đọc đúng worktree của phiên | Đã chốt |
| [ADR-0021](ADR-0021-vietnamese-search.md) | Tìm mã tiếng Anh từ câu tiếng Việt theo hai lớp | Đã chốt |
| [ADR-0022](ADR-0022-desk-handoff.md) | Giao việc thủ công từ bản bàn giao trong Desk | Đã chốt |
| [ADR-0023](ADR-0023-declaration-chunks.md) | Cắt đoạn theo khai báo và cộng điểm tên định danh | Đã chốt |
| [ADR-0025](ADR-0025-local-agents-in-sandbox.md) | M4 là agent dùng model tại máy chạy trong Desk, có sandbox | Đã chốt |
| [ADR-0026](ADR-0026-git-actions-on-click.md) | Desk ghi Git và nối remote khi người dùng bấm | Đã chốt |
| [ADR-0027](ADR-0027-watch-pull-requests.md) | Desk tự đọc PR và CI của nhánh đang xem | Đã chốt |
| [ADR-0028](ADR-0028-session-host.md) | Agent và terminal chạy trong tiến trình giữ phiên, sống qua lần thoát Desk | Đã chốt |
| [ADR-0029](ADR-0029-several-desks.md) | Cho mở nhiều Desk cùng lúc | Đã chốt |
| [ADR-0030](ADR-0030-desk-in-browser-for-development.md) | Chạy Desk trong trình duyệt khi phát triển | Đã chốt |
| [ADR-0031](ADR-0031-issues-close-with-proof.md) | Issue chỉ đóng khi có minh chứng | Đã chốt |
| [ADR-0032](ADR-0032-measure-the-connection.md) | Đo kết nối internet khi người dùng bật | Đã chốt |

Thêm ADR: lấy số kế tiếp, giữ các mục Bối cảnh, Quyết định, Hệ quả, thêm một dòng vào bảng này. Thay một quyết định thì viết ADR mới và đổi trạng thái bản cũ thành `Đã thay thế`.
