# ADR-0011: Model chọn dòng, FLOW lấy nguyên văn

- Trạng thái: Đã chốt
- Ngày: 2026-12-24, người dùng đồng ý thay quyết định yêu cầu model chép câu
- Yêu cầu: REQ-004, REQ-015

## Bối cảnh

Quyết định ban đầu yêu cầu model chép một câu để FLOW tự tìm dòng. Trong ba lượt đo trên kho lớn, 14 trong 18 câu bị từ chối có bản nháp đúng đáp án. Bốn bản nháp còn lại sai. Các lượt từ chối gồm lỗi chép câu và lỗi khi đối chiếu ý với bằng chứng. Đúng đáp án chưa đủ để kết luận trích dẫn chứng minh được ý.

Thử nghiệm kết hợp số dòng và câu chép đạt 22/30 trên bộ đã dùng, còn hai câu trả sai được chấp nhận. Yêu cầu chép câu vẫn làm mất những đáp án như hậu tố đường dẫn đúng nhưng không khớp câu trích.

## Quyết định

- Mỗi ý kèm bằng chứng gồm nguồn đã hiển thị, dòng đầu và dòng cuối tính cả hai đầu, đếm từ 1. Model chỉ chọn vị trí. FLOW lấy nguyên văn từ đoạn đã lọc và đưa cho model.
- Nếu nhãn đã hiện nhưng khoảng nằm ngoài đoạn, chỉ sửa nhãn khi đúng một đoạn đã hiện khác cùng tệp chứa trọn khoảng. Giữ nguyên số dòng và đối chiếu lại như mọi ý khác. Người dùng duyệt ngày 24/12/2026. Loại nguồn lạ, khoảng đảo ngược, vượt đoạn sau kiểm tra này, dài hơn 24 dòng hoặc không có chữ hay số. Không tự kẹp khoảng hay đoán dòng. Nhật ký ghi mã lý do và số dòng khi quá giới hạn. Người dùng duyệt mức 24 dòng ngày 24/12/2026 sau khi 10 lượt trích dẫn vượt mức năm dòng trong 60 câu đã đo.
- Với tuyến HTTP có tiền tố controller duy nhất trong cùng đoạn, FLOW có thể bổ sung dòng khai báo tiền tố làm căn cứ riêng. Định nghĩa hằng số vẫn được tìm trước khi ghép ngữ cảnh.
- Kiểm tra từng ý với bằng chứng thật. Ý không có căn cứ được đưa vào danh sách chưa xác minh và tính trong cảnh báo. Hết ý thì báo thiếu bằng chứng.
- Dùng tối đa một lượt bổ sung. Nếu mọi ý thiếu vị trí hợp lệ, cho model chọn lại dòng trong cùng đoạn kèm mã lỗi. Nếu hết ý vì lý do khác, tìm trên phần chưa xem. Khi đối chiếu bác ý, lượt bổ sung ưu tiên đoạn đã trích, kèm nhận xét chưa được tin cậy khi đủ chỗ, rồi thêm đoạn mới trong ngân sách còn lại. Model có thể sửa ý hoặc chọn khoảng rộng hơn. Mọi ý mới vẫn qua đối chiếu. Người dùng duyệt ngày 24/12/2026. Từ model sinh chỉ dùng để tìm trong repo. Giữ nhiệt độ 0 và tắt chế độ suy nghĩ.

## Hệ quả

FLOW không còn phát hiện được dòng chọn nhầm nhờ so với câu chép. Một dòng có thật có thể thuộc hàm khác hoặc nói về nghiệp vụ khác. Giữ bước đối chiếu và đo riêng tỉ lệ loại nhầm ý đúng cùng tỉ lệ chấp nhận ý sai. Người dùng vẫn thấy đường dẫn, khoảng dòng và nội dung để tự kiểm tra.
