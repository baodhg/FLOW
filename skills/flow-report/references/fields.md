# Trường của `flow report collect --json`

| Trường | Cách xử lý |
|---|---|
| `repos[].commits` | Việc đã viết, tính theo giờ viết và giờ máy người dùng |
| `commits[].onDefault` | Đã vào nhánh chính |
| `commits[].pushed` | `false` là chưa đẩy lên |
| `commits[].pr`, `tickets` | PR và mã ticket liên quan; `pr: null` là chưa tìm được, không phải không có |
| `repos[].releases` | Tag trên nhánh chính tạo trong khoảng |
| `repos[].worktrees`, `stashes` | Việc dở tại thời điểm chạy lệnh |
| `repos[].pullRequests` | `available: false` nghĩa là chưa biết, không phải bằng 0; nêu `reason` cho người dùng |
| `pullRequests.open[]` | PR đang mở tại thời điểm chạy; `touched: true` là có cập nhật trong khoảng; `checks` là `passing`, `failing`, `pending`, `none` |
| `reviewDecision` | `APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED`; rỗng nghĩa là repo không yêu cầu duyệt, không có nghĩa là chưa ai xem |
| `pullRequests.reviewed` | PR của người khác mà người dùng đã review |
| `repos[].otherAuthors` | Người khác, hoặc chính người dùng với danh tính khác |
| `plans` | Tiến độ, việc còn mở, quyết định chờ, ghi chú theo ngày |
| `previous` | Báo cáo gần nhất; đọc phần hẹn ngày mai để đối chiếu |
| `language` | Ngôn ngữ của dự án, `null` khi chưa có `.flow/` |
| `redacted` | Lớn hơn 0 thì báo người dùng có giá trị giống bí mật trong commit |

`window.includesNow` là `false` khi báo cáo một khoảng đã qua: bỏ `worktrees`, `stashes`, và chỉ giữ PR đang mở có `touched: true`.
