# Nghiệm thu mô hình bằng mắt người dùng

## Nhịp

1. Một lớp một lần duyệt: khối xám → vật liệu → chi tiết → ánh sáng. Không dồn hai món hay hai lớp vào một lần xin duyệt.
2. Có chỗ xem riêng từng món (lab) trước khi xem cảnh ghép; cảnh ghép che lỗi của từng món.
3. Mở đúng trang hoặc món cho người dùng, kèm đường dẫn sâu tới đúng món, đúng góc (ví dụ `lab.html?part=<tên>&view=<góc>`).
4. Nêu 3–6 câu hỏi cần kết luận, mỗi câu có lựa chọn. Ví dụ: "Tỷ lệ lưng ghế so với nhân vật: đạt / cao quá / thấp quá".
5. Chờ kết luận rồi mới sang bước sau. Ghi kết luận và ảnh vào nhật ký việc.

## Tự chấm trước khi đưa

- Đặt món cạnh ảnh tham chiếu, cùng góc, cùng nền.
- Chấm theo từng mã tiêu chí: hình khối, lớp chi tiết, cách phát sáng, tỷ lệ. Mỗi mã ghi đạt, chưa đạt, hoặc không áp dụng.
- Không dùng chữ "chấp nhận được". Món chưa đạt thì nói chưa đạt và nói thiếu gì.
- Hết lỗi kỹ thuật (mặt lật, chân đế) chưa phải là đạt về thẩm mỹ.

## Ánh sáng khi đưa duyệt

- Đèn mặc định hướng thật. Bloom và phát sáng để thấp; người dùng tăng lên chứ không phải giảm xuống.
- Nền tối cho món phát sáng; có ánh hắt để thấy khối.
- Không "ô nhiễm ánh sáng": quầng loang khắp khung, mọi thứ cùng sáng.

## Gói bằng chứng

Theo khuôn [scorecard] trong skill. Tối thiểu:

- ảnh góc chéo, góc trước, góc trên, có nhân vật hoặc vật đối chứng đứng cạnh để so tỷ lệ;
- ảnh dưới bộ đèn đích (ví dụ đêm, trong nhà);
- kết quả `glb_audit` và số tam giác so với ngân sách;
- bảng chấm theo mã tiêu chí;
- lệnh đã chạy để người khác dựng lại được.

## Ảnh đích và tham chiếu

- Ảnh đích gắn vào issue hay tài liệu phải có dòng in đậm ngay dưới: chỉ mang tính định hướng, làm giống hệt là không đạt.
- Không dán link mạng xã hội vào issue; thay bằng ảnh tự dựng hoặc ảnh chụp có ghi nguồn ngoài repo.
- Chỉ học kỹ thuật từ repo tham chiếu; repo không có giấy phép thì không chép tệp nào.

## Khi bị trả lại

- Ghi nguyên văn điều người dùng chỉ ra và vị trí (khoanh trên ảnh nếu có).
- Tìm nguyên nhân gốc bằng phép đo trước khi sửa, ví dụ z-fighting thì tìm cặp mặt bằng `glb_audit`, không chỉnh mắt.
- Nếu là lỗi mà một phép đo bắt được, thêm phép đo đó vào cổng của dự án để không lặp lại.
