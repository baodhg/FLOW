# ADR-0011: Model chọn dòng, FLOW lấy nguyên văn

- Trạng thái: Đã chốt
- Ngày: 2026-12-24, người dùng đồng ý thay quyết định yêu cầu model chép câu
- Yêu cầu: REQ-004, REQ-015

## Bối cảnh

Quyết định ban đầu yêu cầu model chép một câu để FLOW tự tìm dòng. Trong ba lượt đo trên kho lớn, 14 trong 18 câu bị từ chối có bản nháp đúng đáp án. Bốn bản nháp còn lại sai. Các lượt từ chối gồm lỗi chép câu và lỗi khi đối chiếu ý với bằng chứng. Đúng đáp án chưa đủ để kết luận trích dẫn chứng minh được ý.

Thử nghiệm kết hợp số dòng và câu chép đạt 22/30 trên bộ đã dùng, còn hai câu trả sai được chấp nhận. Yêu cầu chép câu vẫn làm mất những đáp án như hậu tố đường dẫn đúng nhưng không khớp câu trích.

## Quyết định

- Mỗi ý kèm bằng chứng gồm nguồn đã hiển thị, dòng đầu và dòng cuối tính cả hai đầu, đếm từ 1. Model chỉ chọn vị trí. FLOW lấy nguyên văn từ đoạn đã lọc và đưa cho model.
- Loại nguồn lạ, khoảng đảo ngược, vượt đoạn, dài hơn 24 dòng hoặc không có chữ hay số. Không tự kẹp khoảng hay đoán dòng. Nhật ký ghi mã lý do và số dòng khi quá giới hạn. Người dùng duyệt mức 24 dòng ngày 24/12/2026 sau khi 10 lượt trích dẫn vượt mức năm dòng trong 60 câu đã đo.
- Với tuyến HTTP có tiền tố controller duy nhất trong cùng đoạn, FLOW có thể bổ sung dòng khai báo tiền tố làm căn cứ riêng. Định nghĩa hằng số vẫn được tìm trước khi ghép ngữ cảnh.
- Kiểm tra từng ý với bằng chứng thật. Ý không có căn cứ được đưa vào danh sách chưa xác minh và tính trong cảnh báo. Hết ý thì báo thiếu bằng chứng.
- Dùng tối đa một lượt bổ sung. Nếu mọi ý thiếu vị trí hợp lệ, cho model chọn lại dòng trong cùng đoạn kèm mã lỗi. Nếu hết ý vì lý do khác, tìm trên phần chưa xem. Từ model sinh chỉ dùng để tìm trong repo. Giữ nhiệt độ 0 và tắt chế độ suy nghĩ.

## Hệ quả

FLOW không còn phát hiện được dòng chọn nhầm nhờ so với câu chép. Một dòng có thật có thể thuộc hàm khác hoặc nói về nghiệp vụ khác. Giữ bước đối chiếu và đo riêng tỉ lệ loại nhầm ý đúng cùng tỉ lệ chấp nhận ý sai. Người dùng vẫn thấy đường dẫn, khoảng dòng và nội dung để tự kiểm tra.

**Thử nghiệm ngày 24/12/2026**

Người dùng duyệt thử đưa đoạn bị bác cùng lý do và đoạn mới vào lượt bổ sung, đồng thời sửa nhãn khi duy nhất một đoạn đã hiện cùng tệp chứa trọn khoảng dòng. Trong 21 câu đã lộ, bản thử nhận hai câu sai mới ở nhóm bốn nháp sai cần chặn. Theo điều kiện nghiệm thu, giữ cách đối chiếu và chọn nguồn trước thử nghiệm. Hai thay đổi được đo chung nên chưa kết luận được tác động riêng của việc sửa nhãn.
