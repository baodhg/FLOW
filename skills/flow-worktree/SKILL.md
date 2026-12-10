---
name: flow-worktree
description: Dùng khi có từ hai luồng việc trở lên trên cùng một repo — nhiều phiên agent, nhiều subagent độc lập, sửa gấp giữa lúc đang làm dở, đo một ref khác mà không động vào cây hiện tại, hoặc khi cây làm việc đang bị phiên khác dùng. Người dùng hay nói "chạy song song", "tách ra làm riêng", "làm cùng lúc mấy việc", "worktree".
---

# flow-worktree — việc song song

Một việc song song một worktree, vì hai tiến trình chung một cây làm việc sẽ ghi đè nhau mà không ai báo lỗi.

## Lệnh

```
flow wt new <slug> --repo <repo> --base <ref>
flow wt list
flow wt context <slug>
flow wt done <slug>
```

- `wt new`: tạo worktree và nhánh, mang theo tệp ngữ cảnh cục bộ, vì git bỏ qua chúng nên chúng không tự sang.
- `wt context`: xem trước tệp ngữ cảnh nào sẽ chép về cây chính, tệp nào xung đột.
- `wt done`: đóng worktree. Chỉ dùng `--force` khi người dùng đồng ý.

## Điều `wt done` đảm bảo

- Đối chiếu ba chiều ngữ cảnh: bản gốc lúc tách, bản trong worktree, bản ở cây chính. Chỉ một bên đổi thì lấy bên đó.
- Không ghi đè khi cả hai bên cùng đổi, mà để lại cho bạn xử lý.
- Gỡ link trước khi xoá, vì xoá cưỡng bức có thể đi xuyên link và xoá nội dung thật ở cây gốc.

## Đóng worktree sau khi giao

Khi bàn giao sau merge hoặc dọn danh sách của một repo, đối chiếu theo từng đường dẫn. Rà cả checkout còn tên nhánh và checkout detached đang hiện trong công cụ quản lý.

1. Cập nhật ref theo dõi remote rồi đối chiếu worktree, nhánh local, PR hoặc MR và nhánh đích. Remote vắng hoặc upstream báo `gone` là dấu hiệu để tra cứu. Nhánh mới có thể chưa từng push.
2. Xác minh tip local đã vào nhánh đích hoặc khớp tip của PR hoặc MR đã merge, với commit squash hoặc rebase đã có bằng chứng tương ứng trên nhánh đích. Kiểm cả thay đổi chưa commit, tệp chưa theo dõi, môi trường thử đang dùng, phiên và terminal gắn worktree. Giữ mục còn chứa việc dở hoặc lịch sử chưa được xác nhận.
3. Hoà giải ngữ cảnh theo `flow wt context` nếu có đăng ký. Lưu phần ngữ cảnh hoặc bằng chứng cần giữ và xử lý xung đột trước khi gỡ. Dừng tiến trình thử đã thuộc về việc vừa giao sau khi xác minh đường dẫn và tiến trình sở hữu cổng.
4. Gỡ worktree qua công cụ đang quản lý nó. Đóng đăng ký Flow nếu có, và xoá nhánh local đã được chứng minh an toàn. Sau squash, phép kiểm tổ tiên của Git có thể từ chối xoá nhánh. Chỉ xoá theo tip đã kiểm sau khi xác nhận lại ref ngay trước thao tác.
5. Kiểm lại danh sách worktree Git, ref local, đăng ký Flow, sidebar và các cổng liên quan. Ghi lý do cụ thể cho mục còn giữ hoặc tạm ẩn. Khi phiên đang đứng trong worktree cần dọn, theo dõi việc bàn giao từ một worktree khác.

## Trong worktree

- `cd` bằng đường dẫn tuyệt đối, và kiểm `pwd`, vì lệnh chạy nhầm cây sẽ sửa nhầm việc.
- Cài phụ thuộc riêng. Link phụ thuộc từ cây khác làm phép đo sai, vì mã chạy với phiên bản không phải của nhánh này.
- Tắt consumer nền khi dùng chung CSDL, nếu không nó sẽ lấy mất thông điệp của cây kia.
- Điều phối số migration với các nhánh song song, vì hai migration cùng số sẽ va nhau lúc merge.
- Dev server đang chạy có thể phục vụ từ cây khác. Xác nhận thư mục của tiến trình trước khi tin kết quả.
- Kiểm nhánh trước mỗi commit: `git branch --show-current`.

## Subagent

- Mỗi subagent một worktree, phạm vi rõ.
- Không để hai subagent cùng sửa một tệp. Cần sửa chung thì xếp tuần tự.
- Sau mỗi đợt, `flow dup check --base <nhánh gốc>` như ở skill `flow-execute`.

## Khi buộc phải chung cây

- Commit sớm, commit nhỏ, để việc của mình không bị cuốn vào thay đổi của người khác.
- Ghi mốc `git rev-parse HEAD` trước khi bắt đầu, để biết phần nào là của mình.
- `git add` đúng tệp của mình, không dùng `-A`.
- `git status` có thể báo sai do stat cache khi có tiến trình khác đang ghi. Đừng stash hay revert thứ không phải của mình.
- Đo baseline bằng worktree riêng thay vì checkout đè lên cây đang làm:

```
flow wt new baseline --base <ref>
```
