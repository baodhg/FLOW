# Xem ánh sáng trước khi xin duyệt

## Một nguồn chuẩn

- Đèn, bóng đổ, bầu trời, sương, mức phát sáng, ánh xạ tông khai ở một chỗ trong dự án. Trang xem món và game dùng chung chỗ đó; không trang nào tự đặt đèn.
- Mỗi bối cảnh một bộ đèn có tên (ví dụ studio, trong nhà, ngoài trời đêm). Chỗ xem món cho chọn bộ đèn.
- Ảnh duyệt luôn nói rõ bộ đèn nào.

## AO nướng sẵn

- Nướng AO xám vào UV thứ hai, nhân với màu ở lúc vẽ; không nướng màu vào ảnh.
- Nướng từng món riêng, chỉ có sàn làm vật cản; món có mặt trên ở đúng mặt sàn thì tắt sàn khi nướng.
- Làm mềm lightmap một lượt để mất răng cưa ở mép ô.
- Bản xem thử không nướng phải mang dấu hiệu trong tệp xuất để cổng kiểm chặn được khi bị commit.

## Phát sáng và bloom

- Mặc định thấp; người dùng tăng lên khi cần.
- Mức phát sáng theo thang chung (đèn đường, biển, màn hình), không mỗi món một số.
- Bloom chỉ bắt vùng thật sự sáng; ngưỡng đủ cao để mặt sơn sáng không loang.

## Dấu hiệu hỏng cần soi

| Thấy | Thường do |
|---|---|
| Mặt đen kịt, chỉ dưới đèn thật | Pháp tuyến lật hoặc vỏ lộn mặt — chạy `glb_audit` |
| Mặt trên phẳng đen sau khi nướng | Mặt sàn khi nướng trùng mặt trên của món |
| Bóng lạ in lên mặt bàn | Nướng chung nhiều món |
| Cả khung loang sáng | Bloom ngưỡng thấp, phát sáng cao, phơi sáng cao |
| Mối nối nhấp nháy khi di chuyển | Mặt trùng phẳng — `glb_audit --assembled` trên cảnh ghép |
| Một món sáng làm món khác sáng theo | Material dùng chung giữa các instance |

## Đo trên máy thật

Ghi số lời gọi vẽ, số tam giác trên khung và FPS trên GPU yếu nhất dự án hỗ trợ trước khi nói đạt ngân sách. Máy phát triển có GPU tích hợp thì nói rõ đó chưa phải số trên GPU thật.
