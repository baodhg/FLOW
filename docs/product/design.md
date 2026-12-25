# Thiết kế giao diện

Giao diện của FLOW trông ra sao và hoạt động thế nào. Trạng thái: khung, dấu ấn và ngôn ngữ hình khối đã duyệt ngày 2026-12-24. Desk đã có khung, Tìm mã, Tổng quan, Terminal và Cài đặt; phần nào còn dữ liệu mẫu ghi ở [kiến trúc](../architecture/overview.md#desk). Yêu cầu ở REQ-022, REQ-023, REQ-024; lý do chọn công nghệ ở ADR-0010.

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
5. **Mỗi màu một nghĩa.** Màu không đứng một mình, luôn kèm chữ hoặc hình.
6. **Người dùng là dev.** Màn hình theo quy ước của VS Code và Orca, không có câu chữ giải thích thứ cơ bản. Số đếm viết gọn như `+4 −5`, `1/2`; trạng thái là chữ cái hoặc icon. Phần bị bỏ hay bị che vẫn được nêu tên, dưới dạng nhãn gập được.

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
| Thanh bên | Ô tìm chức năng, điều hướng, việc cần người dùng, việc gần đây, Cài đặt ở dưới cùng |
| Thanh trạng thái | Chạy suốt đáy ở mọi màn: model, phần bỏ qua, mức chia sẻ, Harness, máy |
| Kết luận | Câu trả lời, ô hỏi tiếp, nút duyệt |
| Minh chứng | Đoạn mã khi hỏi, diff khi duyệt |
| Dải ngữ cảnh | Các đoạn đã đưa cho model và số token |

Hỏi đáp và duyệt sửa mã dùng chung khung này; phần duyệt sửa chỉ có sau M4.

Thanh bên chỉ dẫn đường và tìm chức năng. Ô tìm mã nằm trong workspace, cùng danh sách kết quả và cả tệp đang đọc; vùng đọc mã được nhiều chiều ngang nhất.

| Thao tác | Chuột | Bàn phím |
|---|---|---|
| Đổi độ rộng hai cột | Kéo vạch giữa, bấm đúp để chia đôi | Mũi tên khi đang chọn vạch |
| Đảo hai cột | Nút đảo, hoặc kéo tiêu đề cột sang bên kia | Nút đảo |
| Đổi độ rộng thanh bên | Kéo mép phải | Mũi tên khi đang chọn mép |
| Gập thanh bên | Nút gập, hoặc kéo thật hẹp | `⌘B` hoặc `Ctrl+B` |
| Mở bảng tìm chức năng | Bấm ô tìm chức năng | `⌘K` hoặc `Ctrl+K`, kể cả khi thanh bên đang gập |
| Đóng bảng tìm chức năng | Bấm ra ngoài | `Esc`, hoặc `⌘K` lần nữa |
| Mở Cài đặt | Bấm mục Cài đặt ở thanh bên | `⌘,` hoặc `Ctrl+,` |
| Đi qua từng chỗ khớp | Nút lên, xuống ở đầu tệp | `⌘G` và `⇧⌘G`, hoặc `F4` và `⇧F4` |

- Mọi màn mở đầu bằng đường dẫn và tiêu đề. Đường dẫn nằm trên, chữ 13 px, gồm các cấp cha ngăn bằng `/` nhạt, cấp cuối đậm; cấp nào bấm được thì đưa về màn đó. Tiêu đề bên dưới là tên màn đang đứng, chữ 30 px đậm, 24 px ở vùng hẹp. Màn thuộc repo đi từ "Workspace / tên repo"; Cài đặt áp dụng cho cả máy nên chỉ có tiêu đề, không có đường dẫn.
- Mặc định kết luận bên trái, minh chứng bên phải. Đảo cột thì mỗi phần giữ nguyên độ rộng.
- Cách sắp xếp được nhớ cho lần mở sau.
- Thanh bên khi gập vẫn báo có việc cần quyết.
- Vùng hẹp dưới 720 px thì các phần xếp chồng, nút đảo đổi thứ tự trên dưới.

### Bảng tìm chức năng

- Ô tìm chức năng giãn ra thành bảng ngay tại chỗ, giữ góc trên bên trái. Thanh bên đang gập thì ô thu thành nút kính lúp, vẫn lõm như ô, và bảng giãn ra từ chính nút đó.
- Mỗi dòng có icon, tên chức năng và tên nhóm nằm dưới. Icon dùng màu chữ, không tô màu theo nhóm.
- Dòng đang chọn nổi lên. `↑ ↓` đổi dòng, đi hết thì quay vòng; `Enter` chạy; gõ không dấu vẫn khớp; dòng khớp theo tên đứng trước dòng chỉ khớp theo nhóm.
- Không có dòng nào khớp thì bảng nói rõ không có chức năng khớp với chữ đã gõ.
- Đóng bảng thì con trỏ về lại ô tìm chức năng.

### Tìm mã

Duyệt ngày 2026-12-24; đi theo REQ-025, REQ-026 và REQ-027, làm trong mốc W vì không cần model.

- Cột trái có ô tìm với ba nút `Aa`, `ab`, `.*`, ô phạm vi, câu tóm tắt, số tệp đã đọc, bỏ qua, dòng bị che, rồi danh sách chỗ khớp. Cột phải mở cả tệp tại chỗ khớp đang đứng.
- Ô phạm vi ghi phạm vi bằng chữ, như "Tất cả 77 repo", "3 trong 77 repo" hoặc tên repo khi chỉ chọn một, kèm thư mục gốc. Mở tại một repo hay một thư mục con thì chỉ còn một dòng chữ, không có gì để bấm.
- Bấm ô phạm vi thì bảng chọn repo giãn ra tại chỗ như bảng tìm chức năng. Bảng có ô lọc theo repo, thư mục hoặc nhánh, và nhóm theo thư mục hoặc theo nguồn khi nhiều repo cùng nguồn. Nhóm có dấu chọn một phần. Mỗi dòng có tên, nhánh và số chỗ khớp; chưa tìm thì là số tệp.
- `Enter` chọn hoặc bỏ dòng đang đứng, `⌥Enter` hay nút "Chỉ mục này" chọn riêng một repo hoặc một nhóm, `←` `→` gập mở nhóm. Đổi phạm vi là tìm lại ngay.
- Tệp nằm ngoài repo là một mục riêng. Repo không đọc được vẫn có trong danh sách kèm lý do, không chọn được và được đếm vào phần bỏ qua.
- Phạm vi có hơn một repo thì kết quả nhóm theo repo. Băng tên repo nền lõm, có nhánh và số chỗ khớp, dính ở đầu danh sách ngay từ đầu; dòng cuộn tới thì khuất dưới băng.
- Chưa chọn repo nào thì có nút chọn tất cả. Không khớp trong các repo đã chọn thì có nút tìm trong cả thư mục. Đang đọc thì kết quả hiện dần, có thanh tiến độ và nút dừng; dừng rồi thì ghi rõ kết quả chưa đủ và có nút đọc tiếp.
- Đảo hai cột thì cả hai cột giữ nguyên chỗ đang cuộn.
- Desk hiện tìm bằng BM25 trong một thư mục: mỗi dòng kết quả là một đoạn khớp, ba nút `Aa`, `ab`, `.*` hiện mờ và ghi rõ lõi chưa hỗ trợ cho tới khi có REQ-025, chưa chọn được nhiều repo cho tới khi có REQ-026.

### Terminal

Duyệt ngày 2026-12-24; đi theo REQ-031. Khung nằm ở đáy workspace, dùng chung cho mọi màn trừ khi được phóng to.

- Mỗi tab mang tên tiến trình đang chạy ở tiền cảnh, như `zsh`, `npm`, `cargo`. Trùng tên thì tab sau thêm số thứ tự: `zsh`, `zsh 2`. Đường dẫn đầy đủ của thư mục nằm trong tooltip. Tab có nhiều ô thì kèm số ô và lấy tên theo ô đang chọn.
- Nút `+` mở menu: thư mục hiện tại đứng đầu, rồi các repo và worktree kèm nhánh. Worktree nằm ngoài thư mục đang mở hiện mờ, có ổ khoá, tooltip nêu lý do và đường dẫn cần mở.
- Thanh công cụ có chia ngang, chia dọc, phóng to và gập. Phóng to thì khung chiếm cả workspace; chuyển sang màn khác thì khung về cỡ cũ.
- Ô không có thanh tên. Ô đang chọn có viền màu nhấn; tab chỉ có một ô thì không cần viền.
- Tiến trình thoát thì terminal in một dòng màu chữ phụ kèm mã thoát hoặc tín hiệu, tab có icon đạt hoặc không đạt. Bấm phím bất kỳ trong ô để mở lại ở đúng thư mục cũ; phím giữ, phím tắt và phím cuộn không tính.
- Không mở được terminal thì lỗi và nguyên nhân in màu đỏ ngay trong ô.
- Đầu ra bị bỏ hiện thành nhãn trên thanh công cụ, như `−4 MB`. Bấm vào thì thấy số byte bỏ vì hiện không kịp và giới hạn cuộn 5.000 dòng.
- Chưa có terminal nào thì chỉ có nút Terminal mới.

| Thao tác | Chuột | Bàn phím |
|---|---|---|
| Hiện hoặc gập khung | Mục Terminal ở thanh bên, nút gập | ``⌃` `` |
| Terminal mới | Nút `+` | `⌘T` |
| Chia ngang, chia dọc | Nút trên thanh công cụ | `⌘D`, `⇧⌘D` |
| Đóng ô | Mục Đóng ô trong bảng tìm chức năng | `⌘W` |
| Đóng tab | Nút đóng trên tab | `⇧⌘W` |
| Phóng to, thu về | Nút trên thanh công cụ | `⇧⌘↩` |
| Đổi cỡ | Kéo vạch, bấm đúp để về mặc định | Mũi tên khi đang chọn vạch |

Trừ ``⌃` ``, các phím này có tác dụng khi con trỏ đang ở trong khung.

### Thanh trạng thái

Năm mục dưới đây tạm chốt ngày 2026-12-24. Mỗi mục có icon, nhãn và giá trị; bấm vào thì mở bảng chi tiết ngay phía trên, kèm nút tới đúng module cài đặt.

| Mục | Giá trị | Ẩn được |
|---|---|---|
| Model | Sẵn sàng, đang nạp, không kết nối được, lỗi | Không |
| Bỏ qua | Số tệp và thư mục không đọc; bảng ghi từng lý do và số dòng bị che | Không |
| Chia sẻ | Mức quyền MCP của repo đang mở | Không |
| Harness | Phiên bản, hoặc đang tắt | Có |
| Máy | Swap đang dùng; bảng ghi chip và bộ nhớ | Có |

- Model không trả lời thì nói rõ địa chỉ đã gọi, việc nên làm và phần nào vẫn dùng được.
- Đáy thanh bên và đáy các khung thẳng hàng. Khung trong workspace chỉ có viền mảnh, không đổ bóng xuống thanh trạng thái.
- Thanh cao 24 px, bằng vùng bấm nhỏ nhất, để dành chỗ cho phần đọc mã.
- `Esc` hoặc bấm ra ngoài thì đóng bảng.

### Bảng tài nguyên

Duyệt ngày 2026-12-24; đi theo REQ-034, chỉ có trên macOS. Đợt đầu có CPU, RAM và Mạng.

- CPU, RAM và mạng là ba mục riêng trên thanh menu: mục đang mở có nền sáng riêng, bảng hiện ngay dưới nó và kéo được bằng `⌘`. Mỗi mục có hai dòng: nhãn nhỏ trên, số đậm dưới; mạng ghi tải lên trên, tải xuống dưới. Chữ một màu theo thanh menu; RAM căng thì có thêm tam giác cạnh nhãn.
- Bấm chỉ số nào thì bảng mở đúng mục đó, ngay dưới thanh menu. Bấm lại, bấm ra ngoài hoặc `Esc` thì đóng. Bấm chuột phải có "Mở FLOW" và "Thoát FLOW".
- Bảng giữ một cỡ 356 × 532 ở mọi mục. Trên cùng là cụm chuyển có số đo ngay trong từng ô, nên luôn thấy đủ các chỉ số.
- Mỗi mục đi từ số lớn, biểu đồ hai phút gần nhất, phần cấu tạo, tới danh sách ứng dụng. Rê chuột trên biểu đồ thì các số phía trên và phần cấu tạo đổi theo lúc đó; danh sách ứng dụng luôn là hiện tại.
- Mỗi loại nhân có màu riêng theo năng lực: ngọc cho Tiết kiệm, tím cho Hiệu năng, hồng đậm cho Siêu. Ba màu này chỉ dùng cho nhân CPU, luôn kèm nhãn.
- Các phần của một tổng dùng một màu xanh với độ đậm khác nhau, luôn có nhãn. Tải lên và tải xuống dùng chung một thang.
- Tiến trình gộp theo ứng dụng, dải nền sau tên cho biết tỉ lệ so với ứng dụng đứng đầu. Bấm để xem tiến trình con. Danh sách bị cắt thì ghi số đang hiện trên tổng số.

### Cài đặt

Đi theo REQ-028, lưu theo REQ-029; tạm chốt ngày 2026-12-24. Màn làm việc không đặt nút đổi nền hay kiểu hiển thị ở đầu trang, tất cả nằm ở đây.

| Nhóm | Module |
|---|---|
| Cá nhân | Giao diện, Bố cục, Phím tắt |
| Chức năng | Tìm mã, Ngữ cảnh |
| Kết nối | Model, FLOW Harness, Chia sẻ qua MCP |
| Hệ thống | An toàn, Dữ liệu cài đặt |

- Danh sách module và ô tìm cài đặt ở bên trái, nội dung một module ở bên phải. Ô tìm lọc trên mọi module, gõ không dấu vẫn khớp. Bảng tìm chức năng mở thẳng được từng module.
- Nội dung giãn hết chiều ngang còn lại. Mỗi hàng có icon nói đúng việc, tên, mô tả và điều khiển sát mép phải. Ô icon phẳng vì không bấm được.
- Lựa chọn trong cụm chuyển cũng có icon. Cài đặt dùng bánh răng.
- Đổi là có hiệu lực ngay, không có nút lưu. Mục khác mặc định có nút đưa về mặc định; danh sách module ghi số mục đã đổi.
- Chỉ lưu mục khác mặc định. Giá trị không dùng được thì lấy mặc định, vẫn giữ giá trị cũ và nêu tên ở Dữ liệu cài đặt.
- Địa chỉ model ngoài máy bị từ chối ngay tại ô nhập, kèm lý do.
- Nâng quyền chia sẻ của một repo phải xác nhận sau khi xem phần được chia sẻ và phần giữ lại. Hạ quyền thì có hiệu lực ngay.
- Lớp bảo vệ không tắt được hiện là "Luôn bật", không hiện như một công tắc mờ.
- Công tắc bật dùng màu nút chính, không dùng xanh minh chứng hay xanh đạt.
- Bản phát hành chỉ hiện module đã có chức năng thật phía sau.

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
| Nút nguy hiểm | Chữ `#a3152a` trên nền hồng nhạt | Chữ `#ff9ba9` trên nền đỏ sẫm |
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

Nút có chữ luôn có icon nói đúng việc của nút.

| Kiểu nút | Dùng khi | Ví dụ |
|---|---|---|
| Chính | Việc người dùng tới đây để làm, mỗi vùng tối đa một nút | Hỏi, Cho phép |
| Phụ | Việc đi kèm, làm nhầm không mất gì | Chép, Dừng, Xem thêm |
| Nguy hiểm | Xoá hoặc ghi đè nhiều lựa chọn của người dùng | Đưa tất cả về mặc định |
| Chỉ có icon | Việc nhỏ lặp lại ở nhiều hàng, có tên cho trình đọc màn hình | Về mặc định một mục |

Thứ bấm được mà không có chữ, hoặc chữ chỉ là ký hiệu như `Aa`, luôn có tooltip ghi đúng tên, kèm phím tắt nếu có. Chữ bị cắt bằng dấu ba chấm thì tooltip ghi đủ. Tooltip hiện sau 300 mili giây; đang có một tooltip khác hoặc đi tới bằng `Tab` thì hiện ngay; bấm, cuộn, rời chuột hay `Esc` thì đóng. Tooltip là chip đặc ngược màu với nền, không dùng bong bóng mặc định của trình duyệt.

Hai chức năng khác nhau không dùng chung một icon. Kính lúp dành cho ô tìm chức năng và ô lọc; Tìm mã dùng `</>`.

Nút nguy hiểm đứng tách khỏi nút khác và phải có xác nhận trước hoặc hoàn tác ngay sau. Màu đỏ dùng chung với "Không đạt".

Trong ô tăng giảm, số và đơn vị nằm chính giữa hai nút. Ô nhập ở mép phải của hàng thì căn chữ sang phải; khi hàng xếp dọc ở chỗ hẹp thì căn trái.

Kết quả đang chọn trong danh sách chỉ nổi lên, chữ đậm hơn, thanh điểm đổi sang xanh minh chứng. Không thêm vạch hay nền màu.

Nhãn và giá trị là hai loại chữ khác nhau, không nối trên một dòng bằng dấu `·`. Mỗi giá trị đứng cùng nhãn của nó, nhãn nhỏ và nhạt, giá trị đậm. Trạng thái trống của một màn dùng dấu ba thanh và nút làm việc tiếp theo, không có câu giải thích; khung và cột bên trong màn chỉ cần nút.

Các cặp chữ và nền đo ngày 2026-12-24 theo công thức WCAG đều từ 4,5:1 trở lên, thấp nhất là 4,6:1. Nền chuyển sắc được đo ở cả hai đầu. Chưa đo chữ nằm trên kính mờ.

| Thứ | Giá trị |
|---|---|
| Chữ giao diện | Plus Jakarta Sans |
| Chữ mã, đường dẫn | JetBrains Mono |
| Vùng bấm nhỏ nhất | 24 px |
| Khe giữa các thẻ | 4 px |
| Khe giữa thanh bên và workspace | 8 px |
| Góc thẻ, góc khung ngoài | 16 px, 20 px |
| Chuyển động đóng, mở, trượt | 150, 250, 350 mili giây |

## Chuyển động

- Giao diện làm việc chỉ chuyển động khi người dùng thao tác hoặc khi một bước đổi trạng thái.
- Bảng tìm chức năng giãn ra trong 250 mili giây, nhanh lúc đầu rồi chậm dần, và co về trong 150 mili giây. Đổi dòng đang chọn thì đổi ngay. Bấm mở lại khi bảng đang co thì bảng giãn ra từ chỗ đang dừng.
- Ngoại lệ duy nhất là vòng xoay của bước đang chạy. Mỗi lúc chỉ có một vòng, quay mượt một vòng mỗi giây. Không còn bước nào chạy thì không còn gì chuyển động.
- Vòng xoay chỉ xoay một lớp riêng nên trình duyệt không phải vẽ lại. Đo ngày 2026-12-24 trên Chrome không giao diện: lúc chỉ có vòng xoay, quay mượt không sắp chữ và không vẽ lại lần nào, còn 12 nấc vẫn cập nhật nhiều hơn. Phần GPU khi model đang chạy chưa đo.
- Bước xong thì vòng xoay dừng ở góc đang quay rồi khép kín, đổi xanh lá thành dấu tick. Icon nổi lên: phồng nhẹ tới khoảng 1,14 lần rồi về cỡ cũ trong 350 mili giây, nền lõm mờ dần thành nền nổi. Đường nối chạy xuống, và vòng xoay của bước kế chỉ hiện khi icon trước đã nổi xong.
- Lúc chuyển bước, chữ đổi độ đậm ngay một lần, không đổi dần, để chữ không phải sắp lại ở mỗi khung hình.
- Trang giới thiệu dùng GSAP cho màn mở đầu và các đoạn theo tay cuộn.
- Người dùng bật giảm chuyển động hoặc giảm trong suốt thì nhận trang tĩnh, nền đặc, đủ nội dung.

## Chưa có

- Bản duyệt cho màn máy và model, đang tải và lỗi.
- Số đo vòng xoay mượt có làm model sinh chữ chậm đi không, đo khi model đang chạy trên máy thật.
- Số đo thật về độ mượt và mức dùng GPU, kiểm trong ứng dụng Safari, bằng VoiceOver và trên màn hình cảm ứng thật.
