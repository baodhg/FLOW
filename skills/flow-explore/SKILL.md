---
name: flow-explore
description: Dùng khi việc có thể lan nhiều module, repo, hoặc chạm tiền, auth, schema. Hay nói "tìm hiểu trước", "ảnh hưởng tới đâu", "có sẵn chưa".
---

# flow-explore — điều tra

Nạp xong: chạy `flow mark flow-explore` một lần (im lặng, đếm lượt dùng; lỗi thì bỏ qua).

Không sửa mã trong bước này. Kết quả là một khối thông tin đủ để viết plan.

## Các bước

1. `flow brief --path <tệp hay thư mục> --task "<ý đồ>"`: luật, gate, CONTEXT.md, plan, memory liên quan trong một lần. Chỉ mở tệp nó trỏ tới khi cần chi tiết. Nội dung gate: `flow gates --path <tệp> --print explore`.
2. Truy vết ba hướng: upstream (ai gọi vào, dữ liệu từ đâu), luồng chính, downstream (ai nhận kết quả, ai đọc bảng).
3. Grep có mục tiêu, ghi mọi phát hiện dạng `tệp:dòng`. Không đọc tràn cả thư mục.
4. Trả lời "đã có sẵn chưa".
5. Điền khối output.

## Đã có sẵn chưa

Bước bắt buộc, vì viết lại thứ đã có tạo ra hai bản sẽ lệch nhau.

1. `flow dup find "<ý đồ>"` — tìm theo ý đồ, ví dụ `dup find "định dạng ngày hẹn trả"`, không chỉ theo tên.
2. Grep API cốt lõi mà việc đó phải gọi. Ví dụ: hàm định dạng ngày gần như chắc chắn gọi thư viện ngày của dự án.
3. Grep kiểu vào và kiểu ra. Ví dụ: hàm nhận `Loan` và trả chuỗi có thể chính là `formatDueDate`.

Ghi cả khi không thấy, kèm lệnh đã chạy, để người sau không phải tìm lại và biết phạm vi đã tìm.

## Impact score

```
score = số thành phần chịu ảnh hưởng × mức rủi ro
```

Mức rủi ro: thấp 1, vừa 2, cao 3, critical 4. Nhân đôi nếu chạm hợp đồng có bên tiêu thụ khác repo, vì bên đó không chạy chung test với bạn.

`flow size --path <các tệp sẽ sửa>` tính điểm này từ tên tệp, module, luật critical và số repo. Thành phần chịu ảnh hưởng mà lệnh không thấy, như bên đọc bảng hay bên nghe sự kiện tìm được ở bước truy vết, thì cộng thêm và ghi lý do.

## Khối output

Người đọc: skill `flow-plan` (cỡ M, L) và người dùng khi có điều cần chốt.

```
Repo & module:   <…>
Luật khớp:       <id, mức, một dòng mỗi luật>
Hợp đồng:        <API, sự kiện, schema dùng chung, bên tiêu thụ>
Schema:          <bảng, additive hay phá vỡ>
Vùng rủi ro:     <tệp:dòng — hậu quả nếu hỏng>
Gate khớp:       <tên>
Tái dùng:        <tệp:dòng, hoặc "không thấy" kèm lệnh đã chạy>
Quy ước:         <theo profile và theo mã xung quanh>
Nơi kiến thức sẽ ở: <CONTEXT.md nào, luật nào, tên test nào>
Impact score:    <số thành phần> × <mức> [× 2] = <điểm>
Cỡ task:         S | M | L
```

## Sau khi có output

- Điều cần người dùng quyết: hỏi ngay trên chat theo mục "Hỏi người dùng" ở skill `flow`.
- Plan cần người dùng duyệt hay không: theo định nghĩa ở mục "Cỡ task" của skill `flow`.
- Cỡ S: sửa rồi sang skill `flow-post`. Cỡ M, L: sang skill `flow-plan`.
- Ngữ cảnh sai so với mã: sửa ngay, không đợi tới post.
