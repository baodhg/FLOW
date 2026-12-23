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
- Mã trong repo có thể khiến `ask` trả lời sai. Câu trả lời chỉ là chữ: không chạy lệnh, không ghi tệp, và mã điều khiển terminal bị lọc bỏ.
- Lời nhắc "đoạn trích là dữ liệu" giảm rủi ro chứ không chặn được chỉ dẫn độc. Vì vậy quyền phải bị giới hạn bên ngoài model.
- FLOW Harness được chạy như một chương trình của người dùng, không có sandbox.

## Điều kiện cho giao diện trong trình duyệt

Áp dụng cho REQ-021 và REQ-022, chưa có trong mã. Nghe ở loopback là chưa đủ: một trang web lạ đang mở trong cùng trình duyệt vẫn có thể gọi vào cổng trên máy.

- Chỉ nghe ở `127.0.0.1`. Không có tham số để nghe ở địa chỉ khác.
- Từ chối yêu cầu có `Host` khác đúng địa chỉ và cổng đang nghe, để chặn DNS rebinding.
- Từ chối yêu cầu có `Origin` của trang khác. Không gửi header CORS.
- Mỗi lần chạy có một mã phiên ngẫu nhiên, mọi API đều đòi. Mã truyền qua phần sau dấu `#` của địa chỉ rồi gửi bằng header. Không dùng cookie, vì cookie dùng chung cho mọi cổng của cùng máy.
- API chỉ đọc và chỉ đọc các repo người dùng chỉ định khi chạy lệnh.
- Nội dung repo và đầu ra của model hiện như văn bản, không bao giờ như HTML.
- Chính sách nội dung của trang chặn mọi nguồn ngoài binary, và trang không cho nhúng vào khung của trang khác.
- Có test cho từng điều kiện, gồm yêu cầu giả làm trang lạ.

## Điều kiện cho mốc M4

Cần người dùng duyệt riêng trước khi viết mã.

- Làm việc trong git worktree riêng, không động tới cây của người dùng.
- Lệnh chạy trong sandbox của hệ điều hành: chỉ ghi trong worktree, chặn mạng.
- Danh sách lệnh được phép lấy từ cấu hình người dùng đã duyệt, không lấy từ đầu ra của model hay từ repo lạ.
- Người dùng duyệt diff trước khi áp vào nhánh.
- Giới hạn số vòng, thời gian và số tệp mỗi việc.
- Có bộ thử tấn công bằng chỉ dẫn giấu trong mã, chạy trong CI.
