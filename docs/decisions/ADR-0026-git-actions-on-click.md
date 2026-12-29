# ADR-0026: Desk ghi Git và nối remote khi người dùng bấm

- Trạng thái: Đã chốt
- Ngày: 2026-12-28
- Yêu cầu: REQ-033, REQ-048, REQ-049

## Bối cảnh

Desk đã cho thấy từng agent sửa dòng nào, kể cả khi nhiều agent cùng làm trên một nhánh. Để commit phần đó, người dùng vẫn phải sang công cụ khác, và các công cụ Git thông thường không biết dòng nào của agent nào. `run_git` hiện có chỉ dùng để đọc: nó tắt hook, bộ lọc và cấu hình cá nhân, nên không dùng để commit thay người dùng được.

## Quyết định

Ngày 28/12/2026, người dùng duyệt danh sách chức năng Git và chốt "FLOW phải thay thế được các tác vụ đó":

1. Desk ghi vào repo tại máy: stage, bỏ stage, bỏ thay đổi, commit, tạo và đổi nhánh, stash, merge, rebase, cherry-pick, revert. Stage và commit chọn được theo tệp, khối, dòng hoặc phần của một agent.
2. Desk nối remote: fetch, pull, push, tạo PR, xem CI, đọc nhận xét và merge PR.
3. Mỗi việc chỉ chạy khi người dùng bấm. Desk không tự chạy theo giờ, theo sự kiện hay theo lời agent. Ngoại lệ duy nhất là đọc PR và CI theo [ADR-0027](ADR-0027-watch-pull-requests.md). Việc nối remote phải nêu nơi nhận trước khi chạy.
4. Bỏ thay đổi phải hỏi lại và hoàn tác được. Huỷ merge hoặc rebase phải hỏi lại. Kết quả giải quyết xung đột ghi khi bấm và hoàn tác được. Không có force push và `reset --hard`.
5. Thêm tệp vào `.gitignore`, và bỏ track tệp đã lỡ add hoặc commit. Người dùng yêu cầu ngày 29/12/2026: tệp secret như `.env` vừa xuất hiện là phải cảnh báo để đưa vào `.gitignore`. Desk chỉ cảnh báo, không tự ghi.
6. Người dùng duyệt ngày 29/12/2026 menu của nút Commit: Commit (Amend), Commit & Push, Commit & Sync và Commit & tạo PR. Mỗi mục là một lần bấm chạy nhiều bước theo đúng tên, mục nối remote ghi nơi nhận. Bước nào hỏng thì dừng ở đó và nêu lỗi, commit đã tạo vẫn giữ. Amend chỉ nhận commit chưa có ở remote nào, nên không cần force push. Sync là fetch, pull khi có commit mới rồi push; pull bị xung đột thì không push.
7. Người dùng duyệt cùng ngày hộp xử lý xung đột ba phần Current, Incoming, Result. Bấm Đánh dấu resolved thì Desk ghi Result vào tệp rồi `git add`; Desk không tự chọn bên nào. Hoàn tác trả cả nội dung tệp lẫn trạng thái xung đột của Git, tới khi merge hoặc rebase đi tiếp.
8. Người dùng duyệt ngày 29/12/2026 nút Skip cho rebase, cherry-pick và revert đang dở. Skip bỏ commit đang xử lý cùng phần đã giải quyết của nó nên phải hỏi lại, trừ khi không còn gì để commit. Merge không có Skip.
9. Người dùng duyệt ngày 29/12/2026: mỗi việc mang theo cây, nhánh, phiên bản người dùng đã thấy, và agent nếu chọn theo agent. Desk chỉ dừng khi chính thứ đã chọn thay đổi; thứ khác đổi thì làm tiếp và hiện ra. Vì vậy Push gửi đúng commit đã hiện: agent commit thêm hay cây đổi nhánh không chặn Push, commit mới nằm lại trong Outgoing. Commit đã thấy không còn trên nhánh thì dừng. Sync phải pull mà có commit chưa thấy thì dừng trước khi push. Outgoing nêu từng commit sắp gửi và agent của nó. Commit nối thành chuỗi nên gửi một commit là gửi mọi commit trước nó; muốn gửi riêng một agent thì cần nhánh riêng.
10. Người dùng duyệt ngày 29/12/2026: push báo lỗi mà remote chưa trả lời nhận hay từ chối thì Desk hỏi lại đúng địa chỉ vừa push bằng `git ls-remote`, một lần cho mỗi địa chỉ, chỉ đọc nhánh vừa gửi. Việc hỏi là phần cuối của lần bấm đó, không chạy riêng. Desk không tự push lại.

Đã cân nhắc từ chối Push khi có commit mới, như Commit từ chối khi phần đã stage đổi. Bỏ, vì nhiều agent commit liên tục thì người dùng phải bấm lại mãi, trong khi thứ họ chọn gửi không đổi.

Lệnh ghi đi qua `run_git_as_user`, tách khỏi `run_git`. Nó dùng tên tác giả, chữ ký, bộ lọc và hook của người dùng, như khi gõ lệnh trong terminal. Commit bị từ chối nếu nhánh hoặc nội dung đã stage khác với bản người dùng vừa xem.

Phần của một agent chỉ gồm các dòng Desk đã xác minh. Dòng chưa rõ tác giả, dòng đã che và tệp gán theo giờ sửa không được stage theo agent, và Desk nêu số tệp còn lại.

## Hệ quả

Quy tắc "FLOW không tự gửi dữ liệu ra ngoài máy" giữ nguyên nghĩa cho mọi việc ghi: Desk không tự làm, người dùng bấm từng việc. CLI và FLOW MCP vẫn chỉ đọc Git.

Hook chạy với toàn quyền của người dùng, ngoài sandbox của agent. Agent sửa được script hook nằm trong cây, ví dụ `.husky/`, nên người dùng cần xem diff trước khi commit. Giới hạn này ghi ở [tài liệu an toàn](../architecture/security.md).

Làm theo nhiều PR. Phần đã có và chưa có ghi ở REQ-049.

Đổi nhánh, merge, rebase, pull và stash thay tệp dưới chân mọi agent đang chạy trong cây. Desk nêu tên các agent đó và chờ xác nhận trước khi làm.
