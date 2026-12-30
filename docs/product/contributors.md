# Thu hút người đóng góp

Mục tiêu ở REQ-019. Giấy phép, thời điểm mở và ngôn ngữ đã chốt ở ADR-0008; các biện pháp còn lại là đề xuất.

## Repo Orca cho thấy gì

Số liệu `stablyai/orca` lấy từ GitHub ngày 2026-12-23.

| Quan sát | Số liệu |
|---|---|
| Quy mô sau 9 tháng | 207.293 sao, khoảng 1.277 người đóng góp, 35.802 PR đã gộp |
| Mức tập trung | 5 người đứng đầu chiếm 77% đóng góp của nhóm 100 người đứng đầu; người thứ 100 có 6 |
| Lúc khởi đầu | Mẫu ngày 2026-04-15: 16 trên 17 PR đã đóng là của nhóm lõi |
| Tồn đọng | 6.665 PR và 8.584 issue đang mở |

Trong năm ngày lấy mẫu, nhóm lõi gộp PR với trung vị từ 0,5 tới 4,4 giờ, còn người ngoài từ 1,8 tới 150 giờ. Nhóm lõi ở đây là tài khoản có từ 300 đóng góp, vì GitHub không lộ đủ thành viên của tổ chức. Mẫu nhỏ, chỉ nên đọc theo hướng.

Suy luận từ số liệu: nhóm lõi làm ra sản phẩm có người dùng trước, người đóng góp đến sau. Orca có công ty và một nhóm làm liên tục; FLOW hiện có một người, nên không lấy quy mô của Orca làm chỉ tiêu.

## Học và không học

| Orca làm | FLOW |
|---|---|
| Hướng dẫn đóng góp có lệnh cài và lệnh kiểm tra chạy được ngay | Làm theo |
| PR của người ngoài phải gắn issue, nhỏ, một chủ đề, nêu cách kiểm và rủi ro | Làm theo với mẫu ngắn hơn, trừ việc bắt buộc gắn issue ([ADR-0031](../decisions/ADR-0031-issues-close-with-proof.md)) |
| Yêu cầu khai báo model AI đã dùng | Làm theo, khớp ADR-0006 |
| Phát hành đều, có tường ghi công người đóng góp | Làm theo khi đã có người dùng |
| Mẫu PR hơn 80 dòng | Không, quá nặng với dự án mới |
| Người giữ repo thường viết lại PR của người ngoài thành PR mới | Không; sửa trên PR gốc để tác giả giữ tên trong commit |

## Việc người mới làm được mà không cần hiểu cả lõi

| Đóng góp | Cần gì | Có từ |
|---|---|---|
| Kết quả `bench` trên máy của họ | Chạy một lệnh, gửi tệp JSON | M1 |
| Câu hỏi và đáp án cho bộ đo tìm kiếm, trên repo công khai | Biết repo đó | M2 |
| Mẫu nhận diện bí mật | Một mẫu và một test | M1 |
| Tách định danh, từ dừng cho ngôn ngữ khác | Một bảng và một test | M3 |
| Runtime khác như Ollama hoặc MLX | Một giao diện runtime ổn định, hiện chưa có | Sau M1 |

Kết quả `bench` là lối vào rẻ nhất, và cho FLOW thứ một người không tự có: số đo trên nhiều loại máy.

Trước khi nhận kết quả từ người ngoài, `bench` phải đọc được phần cứng trên Linux; tên model và phiên bản runtime đã có. Kết quả JSON hiện không chứa đường dẫn hay mã nguồn; giữ nguyên như vậy.

## Thứ tự

1. Cuối M1: chốt tên công khai. Hướng dẫn đóng góp, chính sách bảo mật, mẫu issue và mẫu PR đã có từ ngày 2026-12-24. Dựng thử trên máy sạch. Repo đã công khai từ ngày 2026-12-23, chưa quảng bá.
2. Cuối M2: có `ask` để xem ngay kết quả thì mới giới thiệu rộng, kèm bản cài sẵn, video ngắn và số đo thật.
3. Sau đó: giữ 5 tới 10 issue nhỏ có tệp liên quan và cách kiểm; phản hồi PR đầu tiên của mỗi người trong 48 giờ.

Đo bằng số người gộp được PR thứ hai và thời gian chờ phản hồi đầu tiên. Số sao không phải thước đo.
