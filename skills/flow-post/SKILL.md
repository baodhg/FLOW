---
name: flow-post
description: Dùng khi vừa sửa mã và sắp nói xong, sắp mở PR, kể cả sửa một dòng. Hay nói "xong chưa", "chốt lại", "mở PR đi", "post".
---

# flow-post — đóng việc

Nạp xong: chạy `flow mark flow-post` một lần (im lặng, đếm lượt dùng; lỗi thì bỏ qua).

Đi đủ các bước theo thứ tự. Việc cần người dùng cho phép thì hỏi trên chat. `flow plan status <slug> VERIFYING` ở đầu nếu có plan.

## 1–2. Phần máy kiểm

`flow post --check` (thêm `--base <nhánh gốc>` khi so cả nhánh). Một bảng gồm verify (đủ khi cỡ L), `flow check` (bí mật, chú thích, lộ harness, tên, DRY), `CONTEXT.md` của module đã chạm (chỉ gợi ý, ⚠), và task còn mở trong plan. Mục ✗ thì sửa mã cho qua, không nới công cụ, rồi chạy lại. Mã thoát khác 0 nghĩa là chưa được nói xong.

- Bước verify bị bỏ qua không phải là xanh; ghi rõ bước nào và vì sao. Đỏ thì phân biệt đỏ sẵn so với mốc và đỏ do mình.
- Bộ test nặng mà CI phủ thì đẩy nhánh và đọc kết quả CI, không chạy lại trên máy. Chưa có kết quả CI thì chưa ghi là xanh.

## 3. Nghiệm thu thật

Lấy danh sách: `flow gates --changed --print post`.

| Loại thay đổi | Cách nghiệm thu |
|---|---|
| UI | Tự nhìn kết quả thật và viết runbook nghiệm thu; cần trình duyệt trên môi trường thật thì xin phép |
| Bất đồng bộ | Đo ở đầu nhận, không coi gửi thành công là xong |
| Dữ liệu, hạ tầng, phát hành | Runbook, dùng skill `flow-runbook` |
| Logic thuần | Test trong verify ở bước 1–2 là đủ, ghi rõ test nào |

Tiêu chí cần một sự kiện thật mà sự kiện đó chưa xảy ra thì không dựng sự kiện giả và không sửa tiêu chí. Hỏi người sở hữu việc: chờ sự kiện thật, kèm nói nó sẽ đến từ đâu, hay chấp nhận bằng chứng thay thế và ghi rõ đó là thay thế. Ví dụ: tiêu chí cần nhật ký của một lần trả sách trễ thật thì không tự mượn rồi trả trễ để lấy nhật ký.

## 4. Review cả nhánh

Dùng skill `flow-review` trên toàn bộ diff so với nhánh gốc, vì lỗi hay nằm ở chỗ các task ghép với nhau.

## 5. Cập nhật ngữ cảnh

- `CONTEXT.md` của module đã chạm: sửa phần lệch, sinh nếu thiếu (`flow context missing --changed`), xem skill `flow-context`
- `.flow/coverage.md`: `flow context coverage`
- `.flow/contracts.md` khi hợp đồng đổi
- Luật và memory qua skill `flow-learn`

## 6. Xử lý ma sát

Đọc ledger, mục `friction`. Mỗi mục chọn một:

- Vá ở dạng rẻ nhất có tác dụng: sửa `CONTEXT.md`, thêm luật, thêm memory, thêm test.
- Thứ thuộc về bộ skill: đề xuất cho người dùng trên chat, theo mục ranh giới ở skill `flow-learn`. Không tự sửa bộ skill.
- Không đáng làm: ghi một dòng vì sao.

## 7. Sức khoẻ

`flow doctor`.

## 8. Giao theo `autonomy.level`

- `local`: để commit trên nhánh, báo tên nhánh.
- `pr`: `flow prmsg <tệp mô tả>` rồi push và mở PR.
- `merge`: như `pr`, merge khi cổng xanh, trừ phần thuộc `branches.ownerOnly`.

Viết mô tả từ `<gói>/templates/pr-description.md` hoặc template của repo. Không nhắc harness.

## 9. Dọn sau khi merge

Xác nhận PR hoặc MR đã merge vào nhánh đích. Đối chiếu worktree và nhánh cục bộ theo mục đóng worktree của skill `flow-worktree`. Bước này cũng áp dụng khi người dùng merge qua giao diện rồi quay lại yêu cầu bàn giao.

- Xác nhận cả worktree, nhánh cục bộ, đăng ký worktree và mục trong giao diện quản lý đã được dọn nếu đủ điều kiện. Trạng thái đã merge trên dịch vụ lưu trữ và trạng thái đã dọn trên máy là hai phép kiểm riêng.
- Nếu đang bàn giao PR hoặc MR chờ merge, giữ tài nguyên cần dùng cho review. Ghi đường dẫn worktree và điều kiện để chạy lại bước này.
- Nếu phiên hiện tại còn dùng worktree đã merge, giao việc dọn cho một phiên ở worktree khác sau khi phiên hiện tại kết thúc. Ghi rõ tài nguyên còn lại và điều kiện dọn. Chỉ báo đã dọn khi kiểm lại thành công.

## 10. Đóng plan

`flow plan status <slug> DONE`. Còn nợ thì `PARKED`, ghi vào mục 8 của plan.

## Báo cáo

Người đọc: người dùng, trên chat.

Giữ đúng khuôn, ô nào không làm thì ghi lý do, không xoá dòng.

```
Verify:      <lệnh> — <xanh hay đỏ>, <đỏ sẵn nào>
Test:        <thêm ca nào, đã thấy đỏ trước chưa>
Vệ sinh:     <kết quả check --base>
Nghiệm thu:  <đã đo gì, ở đâu, thấy gì>
Review:      <đúng plan? chất lượng? số mục chặn đã xử lý>
Ngữ cảnh:    <tệp đã cập nhật>
Ma sát:      <đã vá gì, đề xuất gì>
Giao:        <nhánh hoặc PR>
Dọn:         <worktree, nhánh, đăng ký, cổng đã dọn hoặc điều kiện còn chờ>
Đã bỏ qua:   <việc gì, vì sao, ai cần làm>
```
