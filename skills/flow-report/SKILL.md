---
name: flow-report
description: Dùng khi cần báo cáo việc đã làm: cuối ngày, standup, cuối tuần. Hay nói "báo cáo", "hôm nay làm gì", "daily", "standup".
---

# flow-report — báo cáo công việc

Nạp xong: chạy `flow mark flow-report` một lần (im lặng, đếm lượt dùng; lỗi thì bỏ qua).

Máy gom dữ liệu, bạn viết thành lời, người dùng chọn nội dung. Bước này không sửa mã, không tự gửi báo cáo đi đâu.

## Luật

- Mỗi dòng phải truy được về nguồn: commit, PR, task, tag, hoặc lời người dùng. Việc chỉ có lời người dùng thì đánh dấu là tự khai trong lúc nháp.
- Hạn hoàn thành chỉ lấy từ người dùng. Chưa có thì hỏi, họ không nêu thì không ghi hạn.
- Ghi đúng mức đã đạt, ngay sau tên việc: "đã merge", "đã vào nhánh chính", "đã gắn tag vX". "Đã QA" và "đã deploy" chỉ ghi khi người dùng xác nhận. Không viết câu ngụ ý người dùng cuối đã dùng được khi chưa có xác nhận deploy.
- Không đoán giờ làm từ commit. Giờ làm chỉ lấy khi người dùng khai.
- Tiến độ chỉ ghi bằng số đếm thật, ví dụ 3/5 task. Không tự ước phần trăm.
- Mã ticket chỉ lấy từ `tickets` hoặc lời người dùng, không tự đặt.
- Chỉ báo cáo việc của chính người dùng. Không đưa tên hay việc của đồng nghiệp từ `otherAuthors` vào báo cáo.
- Tên việc nói điều đã làm được, không chép tiêu đề commit.
- Không in bí mật. Không nhắc tên quy trình hay công cụ này trong báo cáo, trừ khi đó chính là sản phẩm được báo cáo.

## 1. Đọc dữ liệu

Chạy cho ba khoảng để có số liệu đưa vào câu hỏi. Người dùng đã nêu khoảng thì chỉ chạy khoảng đó.

```
flow report collect --json --since today
flow report collect --json --since last-workday
flow report collect --json --since week
```

Người dùng làm nhiều repo trong một workspace thì thêm `--all`. `--since` còn nhận `yesterday`, `since-last`, hoặc `YYYY-MM-DD`, có thể kèm `--until YYYY-MM-DD`. `--day-starts-at 4` tính việc làm trước 4 giờ sáng vào ngày hôm trước.

Ý nghĩa từng trường JSON và cách xử lý: [references/fields.md](references/fields.md). Đọc khi chưa chắc một trường.

## 2. Hỏi mục đích, khoảng, tiêu chí

Theo mục "Hỏi người dùng" ở skill `flow`. Đã rõ từ lời người dùng thì bỏ câu đó. Ba câu này gửi trong một lần. Câu trả lời ở đây không ghi vào plan.

| Câu | Lựa chọn |
|---|---|
| Mục đích | Báo cáo ngày, Báo cáo miệng, Tự xem lại, Standup hoặc báo cáo tuần |
| Khoảng thời gian | "Theo mục đích" (mô tả ghi khoảng của từng mục đích), Hôm nay, Từ ngày làm việc gần nhất, Tuần này. Ba mục sau ghi số commit và số PR đã merge. Ngày cụ thể thì gõ vào ô khác |
| Tiêu chí | "Dùng bộ mặc định" (mô tả ghi bộ của từng mục đích), hoặc "Tuỳ chỉnh" |

Hai khoảng có cùng số liệu, ví dụ Hôm nay và Tuần này vào thứ Hai, thì gộp thành một lựa chọn.

Lựa chọn thứ tư gộp hai mục đích vì công cụ hỏi chỉ cho 4 lựa chọn; chọn nó thì bước 4 hỏi thêm là loại nào. CLI không có giới hạn đó thì liệt kê đủ 5 mục đích.

| Mục đích | Khoảng mặc định | Bộ tiêu chí mặc định |
|---|---|---|
| Báo cáo ngày | `today` | Blocker, Ngày mai |
| Báo cáo miệng | `today` | Blocker, Rủi ro |
| Tự xem lại | `today` | Ngày mai, Việc ngoài code |
| Standup | `last-workday` | Blocker |
| Báo cáo tuần | `week` | Trạng thái chung, Tiến độ, Rủi ro, Quyết định đã chốt |

Ba nhóm On-going, Done, Pending luôn có, không đưa vào câu hỏi. Tiêu chí mặc định cần dữ liệu mà không có thì bỏ và nói rõ.

Chọn "Tuỳ chỉnh" thì hỏi tiếp theo bảng ở [references/custom-criteria.md](references/custom-criteria.md).

`otherAuthors` trông giống chính người dùng thì hỏi, rồi chạy lại với `--author <tên hoặc email>`.

## 3. Gom thành việc

Dùng dữ liệu của khoảng đã chọn; khoảng chưa chạy ở bước 1, như ngày người dùng gõ, thì chạy thêm. Đọc `git show --stat <hash>`, rồi `git show <hash>` với cụm chưa rõ, để hiểu mỗi việc tạo ra kết quả gì.

- Gom commit, PR, task cùng mục đích thành một việc, kể cả khi nằm ở nhiều repo hay worktree.
- Commit cùng `pr` hoặc cùng `tickets` là một việc.
- Commit phát hành và commit cấu hình phụ thì gộp vào việc chính hoặc bỏ.
- Muốn ghi tag cho một việc thì kiểm bằng `git tag --contains <hash>`, không suy từ giờ tạo tag.

## 4–5. Hỏi việc đưa vào, việc đã xong, điều máy không biết

Một lần gọi chọn lựa (tối đa 4 câu), rồi một tin nhắn thường hỏi điều máy không biết: hạn, QA, deploy, blocker, việc ngoài code. Cách hỏi cụ thể: [references/asking.md](references/asking.md). Người dùng đã kể sẵn thì coi lời họ là nguồn chính, không hỏi lại.

## 6–7. Xếp nhóm và viết

Trước khi viết nháp, đọc [references/writing.md](references/writing.md): điều kiện vào Done, On-going, Pending, cách ghi blocker, và cách viết theo khuôn ở [references/templates.md](references/templates.md).

## 8. Lưu

`saveDir` khác `null` thì lưu vào `<saveDir>/<saveStem>-<kiểu>.md`, với kiểu là `daily`, `oral`, `review`, `standup`, `weekly`, rồi báo đường dẫn. Thư mục này chỉ nằm trên máy.

`saveDir` là `null` thì chỉ đưa báo cáo ra chat, không tạo `.flow/`, không tạo tệp trong repo.

## Ca khó

Không có commit, thiếu danh tính, làm qua nửa đêm: xem [references/edge-cases.md](references/edge-cases.md).
