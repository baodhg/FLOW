# Hỏi người dùng khi báo cáo

## Hỏi việc đưa vào và việc đã xong

Một lần gọi, tối đa 4 câu:

| Câu | Lựa chọn |
|---|---|
| Standup hay báo cáo tuần | Chỉ hỏi khi bước 2 chọn mục gộp |
| Đưa việc nào vào | "Tất cả N việc" (mặc định), "Chọn từng việc" |
| Việc nào đã xong | Chọn nhiều. Từ 3 việc trở xuống: liệt kê từng việc và "Không việc nào". Nhiều hơn: "Tất cả", "Không việc nào", "Chọn từng việc" |
| Định dạng | Chỉ cho báo cáo ngày và tuần: Văn bản thường (mặc định), Markdown, Email |

Câu "Việc nào đã xong" chỉ gồm việc chưa tự vào Done theo mục Xếp nhóm ở `writing.md`. Mô tả mỗi lựa chọn ghi bằng chứng: "đã vào nhánh chính", "đã gắn tag v0.3.0", "PR đang mở, CI xanh".

Chọn "Chọn từng việc" thì gửi thêm một lần gọi, mỗi câu 2 đến 4 việc, tối đa 4 câu. Còn nhiều hơn thì gộp các việc gần nhau.

## Hỏi điều máy không biết

Sau các câu trên, gửi một tin nhắn thường rồi dừng chờ, vì đây là thông tin tự do chứ không phải lựa chọn. Chỉ hỏi phần áp dụng:

- Hạn hoàn thành của việc On-going.
- Việc đã QA hay deploy.
- Chi tiết blocker và rủi ro, nếu đã chọn.
- Ngày mai, Giờ làm, Việc ngoài code, Việc phát sinh, nếu đã chọn.
- Đã làm gì khác mà code không thể hiện.
- Ngôn ngữ báo cáo, nếu chưa suy ra được.

Người dùng đưa sẵn ngữ cảnh, ví dụ `/flow-report xong API thanh toán, mai QA test`: vẫn chạy bước 1, coi lời họ là nguồn chính, không hỏi lại điều đã nói. Lời kể lệch với dữ liệu thì nêu cả hai để họ quyết, ví dụ họ nói xong nhưng PR còn mở.
