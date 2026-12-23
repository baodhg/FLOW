# An toàn

## Cần bảo vệ gì

| Tài sản | Mối nguy | Cách giữ hiện nay |
|---|---|---|
| Mã nguồn | Bị gửi ra ngoài máy | Chỉ loopback, không proxy, không theo chuyển hướng |
| Khoá, mật khẩu | Lọt vào ngữ cảnh hoặc log | Bỏ qua tệp nhạy cảm, che dòng giống bí mật |
| Tệp ngoài repo | Bị đọc qua liên kết tượng trưng | Không đi theo liên kết |
| Cây làm việc của người dùng | Bị sửa ngoài ý muốn | Chưa có khả năng ghi |

## Ranh giới tin cậy

- Tin: tham số người dùng gõ, chương trình họ chỉ định.
- Không tin: nội dung repo, đầu ra của model, phản hồi của máy chủ model, đầu ra của FLOW Harness.

Chỉ dẫn nằm trong mã, README hoặc chú thích của một repo không có quyền gì với FLOW.

## Giới hạn đã biết

- Che bí mật dựa trên mẫu nên có thể sót. Không dùng FLOW để chứng minh repo sạch bí mật.
- Lời nhắc "đoạn trích là dữ liệu" giảm rủi ro chứ không chặn được chỉ dẫn độc. Vì vậy quyền phải bị giới hạn bên ngoài model.
- FLOW Harness được chạy như một chương trình của người dùng, không có sandbox.

## Điều kiện cho mốc M4

Cần người dùng duyệt riêng trước khi viết mã.

- Làm việc trong git worktree riêng, không động tới cây của người dùng.
- Lệnh chạy trong sandbox của hệ điều hành: chỉ ghi trong worktree, chặn mạng.
- Danh sách lệnh được phép lấy từ cấu hình người dùng đã duyệt, không lấy từ đầu ra của model hay từ repo lạ.
- Người dùng duyệt diff trước khi áp vào nhánh.
- Giới hạn số vòng, thời gian và số tệp mỗi việc.
- Có bộ thử tấn công bằng chỉ dẫn giấu trong mã, chạy trong CI.
