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
- Ngày 25/12/2026, người dùng duyệt thay giới hạn một lượt bổ sung bằng đọc theo bước. Model chỉ tìm BM25, tìm chuỗi, xem khai báo hoặc đọc khoảng dòng trong các tệp đã quét và che bí mật. Không mở tệp mới. Không chạy lệnh theo yêu cầu model. Nhiệt độ 0.
- Tối đa 16 thao tác đọc, 120 dòng mỗi lần mở. Đếm token theo mẫu chat của máy chủ và chừa chỗ sinh. Chạm trần thì yêu cầu trả lời hoặc báo thiếu bằng chứng. Trả lại vị trí sai cho model sửa tối đa hai lần. Một lần sửa theo góp ý đối chiếu. Tổng cộng tối đa 21 lượt gọi công cụ kể cả trả lời và lượt lỗi. Giữ ý đã xác nhận khi model từ chối sau đó.
- Báo phần lược bỏ cho model và người dùng. Chỉ dẫn dòng đã hiển thị đủ. Mỗi phán quyết gắn trực tiếp lý do với kết luận. Nêu phần câu hỏi còn thiếu và bỏ mục rỗng.

**Bổ sung ngày 25/12/2026 sau khi đo 2ed209f**

- Người dùng duyệt nâng ngân sách mặc định riêng `ask` lên 32.000 token. Với mức cũ 8.000, 7/8 câu thử chạm trần. Mỗi lần tìm lấy tối đa tám đoạn theo cấu hình đã đo. Dùng máy chủ 34.000 token để có đủ chỗ. Khi giảm ngân sách theo máy chủ, nêu cả mức yêu cầu và mức thực dùng.
- Khi sửa vị trí, kèm khoảng có thật chưa xem trong tệp đã quét, tối đa 24 dòng mỗi khoảng, 120 dòng mỗi phản hồi. Phản hồi kèm dòng tính một lượt đọc. Chỉ công nhận dòng hiện đầy đủ sau khi gửi thành công. Dữ liệu bị bỏ vì ngân sách không được dẫn.
- Khi phát hiện dấu mở chưa đóng, cho viết lại toàn bộ một lần trong tổng trần hiện có. Đưa ý vẫn đứt vào nhóm chưa xác minh. Kiểm tra cú pháp này có thể nhầm ký hiệu dùng riêng lẻ hoặc bỏ sót câu đứt không có dấu mở.
- Khi bản sửa có ý được xác nhận, dùng các ý đã xác nhận của bản sửa. Khi từ chối hoặc không còn ý được xác nhận, giữ bản đã xác nhận trước đó.

**Hai chi tiết theo bản thử để người dùng xem lại, chưa được hỏi riêng**

1. Mở rộng trần suy nghĩ 256 token từ mỗi lượt viết nháp sang mọi lượt đọc và trả lời. Đối chiếu vẫn tắt suy nghĩ.
2. Bước đối chiếu xem thêm tối đa 15 dòng mỗi phía. Các dòng này giúp nhận diện ngữ cảnh, không tự trở thành bằng chứng được phép dẫn.

## Hệ quả

FLOW không còn phát hiện được dòng chọn nhầm nhờ so với câu chép. Một dòng có thật có thể thuộc hàm khác hoặc nói về nghiệp vụ khác. Giữ bước đối chiếu và đo riêng tỉ lệ loại nhầm ý đúng cùng tỉ lệ chấp nhận ý sai. Người dùng vẫn thấy đường dẫn, khoảng dòng và nội dung để tự kiểm tra.

**Thử nghiệm ngày 24/12/2026**

Người dùng duyệt thử đưa đoạn bị bác cùng lý do và đoạn mới vào lượt bổ sung, đồng thời sửa nhãn khi duy nhất một đoạn đã hiện cùng tệp chứa trọn khoảng dòng. Trong 21 câu đã lộ, bản thử nhận hai câu sai mới ở nhóm bốn nháp sai cần chặn. Theo điều kiện nghiệm thu, giữ cách đối chiếu và chọn nguồn trước thử nghiệm. Hai thay đổi được đo chung nên chưa kết luận được tác động riêng của việc sửa nhãn.

**Thử nghiệm ngày 25/12/2026**

Trên Qwen3.5-9B-Q4_K_M, lấy cả 35 câu trượt và 40 câu lấy mẫu từ 115 câu đạt của bản nền. B2 cứu 15 câu và mất 1 câu. Ước lượng đạt 115 + 15 − 115 × 1/40 = 127,125 trên 150 câu đã lộ. Số câu sai cốt lõi trên mẫu giảm từ 7 xuống 4, không có câu sai cốt lõi mới. Riêng tuning:4, người dùng chấp nhận ý phụ gán nhầm giới hạn 127.0.0.1 của giao diện web cho địa chỉ model.

Trung vị thời gian mỗi lệnh tăng từ 38,165 lên 42,981 giây, p95 (câu thứ 72 theo thời gian tăng dần) từ 63,072 lên 78,079 giây. Bản thử có thêm proxy và lượt đếm token, điều kiện nguồn điện khác nhau. Đây là ước lượng trên mẫu, chưa phải kết quả kiểm định độc lập.
