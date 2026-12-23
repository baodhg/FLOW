# Thiết kế giao diện

Giao diện của FLOW trông ra sao và hoạt động thế nào. Trạng thái: thiết kế đã duyệt ngày 2026-12-24, **chưa có trong mã**. Yêu cầu ở REQ-022, REQ-023, REQ-024; lý do chọn công nghệ ở ADR-0010.

## Ba nơi, hai giao diện

| Nơi | Là gì | Đọc mã của người dùng |
|---|---|---|
| Localhost | `flow-local ui` mở giao diện làm việc trong trình duyệt | Có, chỉ đọc |
| Desk | Ứng dụng bọc cùng giao diện làm việc đó | Có, chỉ đọc |
| Trang giới thiệu | Trang công khai: FLOW là gì, số đo, cách cài | Không |

## Nguyên tắc

1. **Ruột phẳng, vỏ mềm.** Mã, bảng và số đo nằm trên nền đặc, tương phản cao. Kính mờ chỉ dùng cho lớp nổi như thanh bên và thanh điều hướng. Khối 3D mềm chỉ dùng cho nhận diện.
2. **Kết luận luôn đi cùng minh chứng.** Hai phần thấy được cùng lúc, bấm trích dẫn là tới đúng dòng.
3. **Không giấu phần bị bỏ.** Số tệp bỏ qua, số dòng bị che và phần bị loại luôn có chỗ trên màn hình.
4. **Việc cần người dùng quyết đứng đầu.**
5. **Mỗi màu một nghĩa.** Màu không đứng một mình, luôn kèm chữ.

## Dấu ấn

Ba thanh phồng xếp dọc, dài ngắn khác nhau: vừa là chữ F, vừa là các dòng mã. Thanh giữa màu cam là dòng tìm thấy. Hình này là logo, là hình mở đầu trang giới thiệu, và lặp lại ở thanh ngữ cảnh: mỗi khối là một đoạn, khối xanh là đoạn được trích dẫn. Không thêm hình 3D khác.

## Giao diện làm việc

| Vùng | Chứa |
|---|---|
| Thanh bên | Việc cần người dùng, việc gần đây, tình trạng đọc repo |
| Kết luận | Câu trả lời, ô hỏi tiếp, nút duyệt |
| Minh chứng | Đoạn mã khi hỏi, diff khi duyệt |
| Dải ngữ cảnh | Các đoạn đã đưa cho model và số token |

Hỏi đáp và duyệt sửa mã dùng chung khung này; phần duyệt sửa chỉ có sau M4.

| Thao tác | Chuột | Bàn phím |
|---|---|---|
| Đổi độ rộng hai cột | Kéo vạch giữa, bấm đúp để chia đôi | Mũi tên khi đang chọn vạch |
| Đảo hai cột | Nút đảo, hoặc kéo tiêu đề cột sang bên kia | Nút đảo |
| Đổi độ rộng thanh bên | Kéo mép phải | Mũi tên khi đang chọn mép |
| Gập thanh bên | Nút gập, hoặc kéo thật hẹp | `⌘B` hoặc `Ctrl+B` |

- Mặc định kết luận bên trái, minh chứng bên phải. Đảo cột thì mỗi phần giữ nguyên độ rộng.
- Cách sắp xếp được nhớ cho lần mở sau.
- Thanh bên khi gập vẫn báo có việc cần quyết.
- Vùng hẹp dưới 720 px thì các phần xếp chồng, nút đảo đổi thứ tự trên dưới.

## Trang giới thiệu

Thứ tự: ba thanh dấu ấn xuất hiện một mình khoảng 1,5 giây, rồi tiêu đề, cửa sổ sản phẩm dùng thử được, ngữ cảnh, số đo, lệnh cài và chân trang.

- Số đo lấy từ [lộ trình](roadmap.md), kể cả số chưa đạt, kèm ngày và điều kiện đo.
- Chỉ nói những gì bản phát hành làm được.
- Nội dung không phụ thuộc vị trí cuộn: dừng ở đâu cũng đọc được trọn vẹn.

## Giá trị dùng chung

| Vai trò | Nền sáng | Nền tối |
|---|---|---|
| Nền trang | `#e9ebef` | `#101113` |
| Bề mặt | `#ffffff` | `#1a1b1e` |
| Chữ chính, nút chính | `#14161a` | `#eeeff1` |
| Chữ phụ | `#5b616d` | `#a4a8b2` |
| Minh chứng | `#2f4bff` trên `#e9ecff` | `#a3b1ff` trên `#2a3160` |
| Đạt | `#11663a` trên `#e2f6e9` | `#86dfa7` trên `#173824` |
| Không đạt | `#a3152a` trên `#fde8eb` | `#ff9ba9` trên `#451923` |
| Dấu ấn | `#3f5cff` và `#ff6a3d` | Như nền sáng |

Cam chỉ dùng cho dấu ấn và chấm báo việc cần quyết. Các cặp chữ và nền trên đây đo ngày 2026-12-24 theo công thức WCAG đều từ 5,0:1 trở lên. Chưa đo chữ nằm trên kính mờ.

| Thứ | Giá trị |
|---|---|
| Chữ giao diện | Plus Jakarta Sans |
| Chữ mã, đường dẫn | JetBrains Mono |
| Khe giữa các thẻ | 4 px |
| Góc thẻ, góc khung ngoài | 16 px, 20 px |
| Chuyển động đóng, mở, trượt | 150, 250, 350 mili giây |

## Chuyển động

- Giao diện làm việc chỉ chuyển động khi người dùng thao tác. Không có hiệu ứng chạy liên tục khi model đang sinh chữ, vì hai bên dùng chung GPU.
- Trang giới thiệu dùng GSAP cho màn mở đầu và các đoạn theo tay cuộn.
- Người dùng bật giảm chuyển động hoặc giảm trong suốt thì nhận trang tĩnh, nền đặc, đủ nội dung.

## Chưa có

- Màn tìm mã, máy và model, trạng thái trống, đang tải và lỗi.
- Số đo thật về độ mượt và mức dùng GPU, kiểm trên Safari và màn hình cảm ứng.
