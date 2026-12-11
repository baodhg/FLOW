---
name: flow
description: Dùng trước khi đọc hay sửa mã trong repo có `.flow/` (ở đây hoặc thư mục cha). Hay nói "flow", "quy trình", "luật dự án", "đọc gì trước".
---

# flow — cửa vào

Nạp xong: chạy `flow mark flow` một lần (im lặng, đếm lượt dùng; lỗi thì bỏ qua).

## Bắt đầu

1. `flow where`. Không có `.flow/`: làm theo quy ước sẵn có của repo, không tự khởi tạo (muốn đưa vào quy trình: skill `flow-init`). `flow onboard` còn điều cần chốt: hỏi người dùng trước khi sửa mã.
2. `flow brief --path <tệp sắp chạm>… --task "<ý đồ>"`: một lần gọi trả luật khớp, ngữ cảnh module, plan đang mở, gate, memory gần nhất và cỡ gợi ý. Đủ thì dừng đọc; thiếu mới mở thêm `.flow/PROJECT.md`, `.flow/contracts.md` hay mã. Mỗi tệp đọc thừa lấy chỗ của ngữ cảnh cần về sau.

## Cỡ task

| Cỡ | Dấu hiệu | Đường đi |
|---|---|---|
| S | Một module, vài tệp, không chạm tiền, auth, schema, hợp đồng | Sửa, rồi skill `flow-post` |
| M | Nhiều tệp hoặc nhiều module, cần chia bước | Skill `flow-explore` → `flow-plan` → `flow-execute` → `flow-post` |
| L | Nhiều repo, tiền, auth, schema, sự kiện, luật critical | Như M; ghi plan bằng `flow plan new` rồi xin người dùng duyệt trên chat |

`flow size --path …` (hoặc dòng cỡ trong `flow brief`) tính cỡ và điểm ảnh hưởng kèm lý do. Lệnh chỉ thấy tên tệp: việc đổi tiền hay quyền trong tệp tên chung thì nâng cỡ theo bảng. Post không bao giờ bỏ, kể cả với S.

Plan phải có người dùng duyệt khi có một trong ba: cỡ L; impact score ở `flow-explore` vượt `impact.humanReviewAt`; chạm vùng rủi ro cao hoặc critical. Plan còn lại tự chuyển `APPROVED` khi pre-flight có bằng chứng.

Quay lại bàn giao một thay đổi đã merge: phần hậu merge của `flow-post`, vòng đời worktree theo `flow-worktree`.

## Nguyên tắc

- Kiểm bằng lệnh, không suy luận hay nhớ. Tài liệu có thể cũ, mã là sự thật; thấy lệch thì sửa tài liệu ngay.
- Tái hiện lỗi trước khi sửa. Kết quả rỗng cần đối chứng, vì lệnh sai cũng cho ra rỗng. Biên dịch được chưa phải chạy đúng.
- Đề phòng thất bại im lặng: `catch` rỗng, mặc định che lỗi, consumer bỏ qua thông điệp.
- Tìm mã có sẵn trước khi viết mới. Kiến thức để trong tài liệu module, luật, tên, tên test; không trong chú thích hay thân commit.
- Không nới công cụ kiểm để qua. Luật nào cũng cần cách kiểm.
- Báo cáo trung thực cả phần đỏ và phần bỏ qua. Không in bí mật. Nhánh được bảo vệ do người dùng quyết.

## Khi cần

- Quy ước repo (ngôn ngữ, nhánh, chú thích, commit, PR): [references/conventions.md](references/conventions.md)
- Hỏi người dùng, mẫu câu hỏi, xin duyệt: [references/asking.md](references/asking.md)
- Người dùng sửa cách làm: skill `flow-learn` ngay. Việc song song: skill `flow-worktree`.
- Skill khác — vào dự án: `flow-init`, `flow-sync` · chất lượng: `flow-test`, `flow-review`, `flow-runbook` · kiến thức: `flow-context`, `flow-learn` · hỗ trợ: `flow-worktree`, `flow-secrets`, `flow-report`, `flow-sessions` · chuyên đề: `blender-craft`.
- Lệnh của repo thắng lệnh của bộ skill.
