# ADR-0011: Model chép câu, FLOW tìm số dòng

- Trạng thái: Đã chốt
- Ngày: 2026-12-24
- Yêu cầu: REQ-004, REQ-015

## Bối cảnh

Model nhỏ hay viết sai số dòng và có thể bịa trích dẫn. Người dùng cần mở đúng chỗ để kiểm, và cần biết khi nào câu trả lời không có căn cứ.

## Quyết định

- Model trả JSON theo schema, gồm các ý rời; mỗi ý kèm nguồn đã cho và một câu chép nguyên văn.
- FLOW tìm câu đó trong đúng đoạn đã đưa cho model rồi tự ghi đường dẫn và số dòng. Phần hiện cho người dùng là dòng thật trong tệp, không phải bản model chép.
- Câu trích được so theo từng từ liền nhau, bỏ qua chỗ xuống dòng và dấu chú thích đầu dòng, vì model hay nối các dòng bị ngắt. Câu quá ngắn, thiếu một từ hoặc xuất hiện ở nhiều chỗ trong đoạn thì không được tính.
- Hằng số được nhắc trong đoạn tìm thấy được kèm dòng định nghĩa, để model thấy giá trị chứ không chỉ thấy tên.
- Lượt đầu thiếu bằng chứng thì model đề nghị vài từ, FLOW tìm thêm đúng một lượt trên phần chưa xem. Từ do model đề nghị chỉ dùng để tìm trong repo.
- Ý không có câu nào khớp thì tách sang danh sách chưa kiểm được, kèm cảnh báo. Không còn ý nào thì kết quả là thiếu bằng chứng.
- Tắt chế độ suy nghĩ và đặt nhiệt độ 0 để nhanh và lặp lại được.

## Hệ quả

Trích dẫn luôn trỏ tới dòng có thật, nhưng dòng có thật chưa chắc đã chứng minh đúng ý được viết. Người đọc vẫn cần xem dòng được dẫn; bộ câu hỏi trong `evals/` đo phần này. Câu hỏi không có đáp án trong repo tốn khoảng gấp đôi thời gian vì phải tìm thêm một lượt. Câu trả lời hiện một lần khi xong, không hiện dần.
