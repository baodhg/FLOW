# Thiết kế giao diện

Giao diện của FLOW trông ra sao và hoạt động thế nào. Trạng thái: khung, dấu ấn và ngôn ngữ hình khối đã duyệt ngày 2026-12-24, **chưa có trong mã**. Yêu cầu ở REQ-022, REQ-023, REQ-024; lý do chọn công nghệ ở ADR-0010.

## Ba nơi, hai giao diện

| Nơi | Là gì | Đọc mã của người dùng |
|---|---|---|
| Localhost | `flow-local ui` mở giao diện làm việc trong trình duyệt | Có, chỉ đọc |
| Desk | Ứng dụng bọc cùng giao diện làm việc đó | Có, chỉ đọc |
| Trang giới thiệu | Trang công khai: FLOW là gì, số đo, cách cài | Không |

## Nguyên tắc

1. **Ruột phẳng, vỏ mềm.** Mã, bảng và số đo nằm trên nền đặc, tương phản cao. Phần bấm được có độ sâu theo mục [Độ sâu](#độ-sâu). Kính mờ chỉ dùng cho thanh điều hướng nổi của trang giới thiệu. Khối 3D mềm chỉ dùng cho nhận diện.
2. **Kết luận luôn đi cùng minh chứng.** Hai phần thấy được cùng lúc, bấm trích dẫn là tới đúng dòng.
3. **Không giấu phần bị bỏ.** Số tệp bỏ qua, số dòng bị che và phần bị loại luôn có chỗ trên màn hình.
4. **Việc cần người dùng quyết đứng đầu.**
5. **Mỗi màu một nghĩa.** Màu không đứng một mình, luôn kèm chữ.

## Dấu ấn

Ba thanh phồng xếp dọc, dài ngắn khác nhau: vừa là chữ F, vừa là các dòng mã. Thanh giữa màu cam là dòng tìm thấy. Hình này là logo, là hình mở đầu trang giới thiệu, và lặp lại ở thanh ngữ cảnh: mỗi khối là một đoạn, khối xanh là đoạn được trích dẫn. Không thêm hình 3D khác.

## Độ sâu

Độ sâu nói một phần dùng để làm gì, không phải để trang trí.

| Tầng | Nghĩa | Dùng cho |
|---|---|---|
| Lõm | Chỗ để nhập, hoặc phần đang chờ | Ô tìm, rãnh cụm chuyển, thanh đo, việc đang chờ tới lượt |
| Nổi | Bấm được hoặc đang được chọn | Mục đang chọn, nút phụ, phím tắt, nhãn trạng thái |
| Vồng | Việc chính, mỗi vùng một nút | Nút chính, thông báo |

- Thẻ việc đang chờ có thêm vân chéo, để không chỉ dựa vào bóng.
- Dòng bị che hiện thành một khối lõm có vân chéo và ghi rõ số dòng.
- Bóng và chuyển sắc đứng yên, không chuyển động liên tục.

## Giao diện làm việc

| Vùng | Chứa |
|---|---|
| Thanh bên | Ô tìm mã, điều hướng, việc cần người dùng, việc gần đây, tình trạng đọc repo |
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
| Tới ô tìm mã | Bấm vào ô | `⌘K` hoặc `Ctrl+K`, thanh bên đang gập thì mở ra |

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
| Nền trang | `#edf0f2` xuống `#dfe4e8` | `#1b1d21` xuống `#0b0c0e` |
| Bề mặt | `#ffffff` xuống `#f7f8f9` | `#24272c` xuống `#1a1c20` |
| Phần lõm | `#e6eaed` | `#101215` |
| Chữ chính | `#0e1013` | `#f1f2f4` |
| Chữ phụ | `#555c66` | `#a6abb5` |
| Nút chính | Chữ `#ffffff` trên `#3a3e45` xuống `#17191d` | Chữ `#0e1013` trên `#ffffff` xuống `#d3d7dc` |
| Minh chứng | `#2f4bff` trên `#e2e8ff` | `#a9baff` trên `#232f63` |
| Minh chứng đang chọn | `#ffffff` trên `#2f4bff` | `#0e1013` trên `#4c70ff` |
| Việc cần quyết | `#0e1013` trên `#ff6a3d` | Như nền sáng |
| Đạt | `#11663a`, nền diff `#dcf3e5` | `#86dfa7`, nền diff `#173824` |
| Không đạt | `#a3152a`, nền diff `#fce1e5` | `#ff9ba9`, nền diff `#451923` |
| Dấu ấn | `#3f5cff` và `#ff6a3d` | Như nền sáng |

"Xuống" là chuyển sắc từ trên xuống dưới. Cam chỉ dùng cho dấu ấn và dấu báo việc cần quyết.

Trạng thái luôn có hình riêng, không chỉ dựa vào màu:

| Trạng thái | Cách hiện |
|---|---|
| Đạt, xong | Icon tròn nổi có dấu tick xanh lá. Chữ hiện khi rê chuột và luôn có cho trình đọc màn hình |
| Không đạt, lỗi | Icon tròn nổi có dấu chéo đỏ, kèm chữ |
| Chưa có | Icon tròn nổi có gạch ngang, kèm chữ |
| Đang chạy | Icon tròn lõm có vòng xoay màu chữ chính, kèm tên bước |
| Đang chờ | Icon tròn lõm để trống, kèm tên bước |

Nút có chữ luôn có icon nói đúng việc của nút. Trạng thái trống dùng dấu ba thanh, một câu nói phần này sẽ chứa gì và một câu chỉ cách làm nó hiện ra.

Các cặp chữ và nền đo ngày 2026-12-24 theo công thức WCAG đều từ 4,5:1 trở lên, thấp nhất là 4,6:1. Nền chuyển sắc được đo ở cả hai đầu. Chưa đo chữ nằm trên kính mờ.

| Thứ | Giá trị |
|---|---|
| Chữ giao diện | Plus Jakarta Sans |
| Chữ mã, đường dẫn | JetBrains Mono |
| Vùng bấm nhỏ nhất | 24 px |
| Khe giữa các thẻ | 4 px |
| Góc thẻ, góc khung ngoài | 16 px, 20 px |
| Chuyển động đóng, mở, trượt | 150, 250, 350 mili giây |

## Chuyển động

- Giao diện làm việc chỉ chuyển động khi người dùng thao tác hoặc khi một bước đổi trạng thái.
- Ngoại lệ duy nhất là vòng xoay của bước đang chạy. Mỗi lúc chỉ có một vòng, quay 12 nấc mỗi giây thay vì quay mượt, vì giao diện và model dùng chung GPU. Không còn bước nào chạy thì không còn gì chuyển động.
- Bước xong thì vòng xoay khép kín, đổi xanh lá rồi thành dấu tick, đường nối chạy xuống và bước kế bắt đầu xoay.
- Trang giới thiệu dùng GSAP cho màn mở đầu và các đoạn theo tay cuộn.
- Người dùng bật giảm chuyển động hoặc giảm trong suốt thì nhận trang tĩnh, nền đặc, đủ nội dung.

## Chưa có

- Bản duyệt cho màn tìm mã, máy và model, đang tải và lỗi.
- Số đo vòng xoay có làm model sinh chữ chậm đi không.
- Số đo thật về độ mượt và mức dùng GPU, kiểm trong ứng dụng Safari, bằng VoiceOver và trên màn hình cảm ứng thật.
