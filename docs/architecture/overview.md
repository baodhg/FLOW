# Kiến trúc

## Các tầng

```
4 Giao diện   main · commands
3 Đầu ra      output
2 Khả năng    ask · retrieval · search · definitions · context · bench · page
1 Nguồn       workspace · harness · runtime · machine
0 Nền         error · process · text
```

Một module chỉ được dùng tầng thấp hơn hoặc cùng tầng, và không được tạo vòng. Bảng dưới phải khớp với mã; `tests/docs.rs` kiểm cả ba điều này.

| Module | Tầng | Việc | Dùng |
|---|---|---|---|
| `main` | 4 giao diện | Đọc tham số, in kết quả, chọn mã thoát | `error`, `output` |
| `commands` | 4 giao diện | Mỗi lệnh gọi lõi và soạn kết quả | `ask`, `bench`, `context`, `error`, `harness`, `machine`, `output`, `page`, `runtime`, `search`, `workspace` |
| `output` | 3 đầu ra | Lớp bọc JSON, metadata, cảnh báo, schema | `ask`, `bench`, `context`, `error`, `harness`, `machine`, `page`, `runtime`, `search`, `workspace` |
| `ask` | 2 khả năng | Hỏi model và kiểm từng trích dẫn | `context`, `error`, `harness`, `retrieval`, `runtime`, `search`, `workspace` |
| `bench` | 2 khả năng | Đo tốc độ với prompt lấy từ mã thật | `error`, `machine`, `runtime`, `workspace` |
| `context` | 2 khả năng | Ghép luật và mã trong ngân sách token | `error`, `harness`, `search`, `text` |
| `definitions` | 2 khả năng | Kèm dòng định nghĩa của hằng số được nhắc trong đoạn tìm thấy | `search`, `workspace` |
| `retrieval` | 2 khả năng | Bốn thao tác chỉ đọc và tập dòng đã hiện | `definitions`, `search`, `text`, `workspace` |
| `search` | 2 khả năng | Cắt đoạn theo dòng, xếp hạng BM25 | `error`, `page`, `text`, `workspace` |
| `page` | 2 khả năng | Con trỏ phân trang | `error`, `workspace` |
| `harness` | 1 nguồn | Luật, plan, ghi nhớ từ FLOW Harness (tuỳ chọn) | `process`, `workspace` |
| `machine` | 1 nguồn | Chip, RAM, swap, runtime đã cài | `process` |
| `runtime` | 1 nguồn | Gọi llama-server trên loopback và kiểm trần 256 token suy nghĩ mỗi lượt đọc và trả lời | `error`, `workspace` |
| `workspace` | 1 nguồn | Đọc tệp, bỏ tệp bí mật, che dòng bí mật | `error` |
| `error` | 0 nền | Mã lỗi và gợi ý dùng chung | không |
| `process` | 0 nền | Chạy chương trình khác có giới hạn thời gian | không |
| `text` | 0 nền | Tách từ, bỏ dấu, ước lượng token | không |

Một crate, một binary. Chỉ `main` được in ra màn hình. Mỗi loại dữ liệu ngoài có đúng một cửa vào ở tầng nguồn: tệp qua `workspace`, model qua `runtime`, Harness qua `harness`, phần cứng qua `machine`.

## Truy xuất cho hỏi đáp

`ask` ghép nhiệm vụ và luật Harness, rồi cho model gọi từng thao tác. `retrieval` tìm BM25 kèm định nghĩa, tìm chuỗi không phân biệt hoa thường, nhận diện khai báo bằng biểu thức chính quy hoặc mở khoảng dòng. Danh sách khai báo có thể thiếu hàm nhiều dòng. Khi trùng đường dẫn chuẩn hoá, lệnh dừng trước khi gửi dữ liệu.

Chỉ ghi nhận những dòng hiển thị đầy đủ trong yêu cầu đã gửi. Gộp các dòng liền nhau theo tệp. Trước mỗi lần sinh, `runtime` đếm token sau khi áp mẫu chat, dành 1.536 token đầu ra, thêm 256 khi bật suy nghĩ và 64 dự phòng. Ngân sách không vượt ngữ cảnh máy chủ. Khi thiếu chỗ, bỏ kết quả cuối và báo để model trả lời ngay. Nếu vẫn thiếu, giữ các ý đã xác nhận. Xem [ADR-0011](../decisions/ADR-0011-citations-from-quotes.md).

## MCP sau M2

Theo [ADR-0012](../decisions/ADR-0012-mcp-stdio.md), mỗi client sẽ gọi cùng lõi Rust qua stdio. FLOW kiểm tra repo và quyền, lấy dữ liệu qua các nguồn hiện có, lọc trước khi ghép ngữ cảnh rồi kiểm tra kết quả trước khi trả. Giao diện MCP không chuyển nguyên tham số thành lệnh CLI. Công cụ trạng thái chỉ cho biết khả năng sẵn sàng, không trả toàn bộ báo cáo máy.

## Bất biến

1. Model chỉ chạy trên máy này. Địa chỉ ngoài loopback bị từ chối ngay khi phân tích tham số.
2. Không bỏ nội dung lặng lẽ. Tệp hoặc thư mục bị bỏ qua, dòng bị che, đoạn không vừa ngân sách đều được đếm hoặc nêu tên.
3. Luật mức critical không vừa ngân sách thì báo lỗi, không cắt.
4. Nội dung repo là dữ liệu, không phải chỉ dẫn cho model.
5. FLOW chạy được khi không có FLOW Harness.

## Quyết định

Lý do của từng lựa chọn nằm ở [sổ quyết định](../decisions/README.md).

## Thêm một phần mới

1. Có REQ `agreed` và thuộc mốc hiện tại.
2. Phần đọc tệp đi qua `workspace`, gọi model đi qua `runtime`, chạy chương trình đi qua `process`. Không mở đường thứ hai.
3. Thư viện nằm trong `src/`, CLI chỉ đọc tham số và in kết quả.
4. Hành vi có test trong `tests/`, đặt theo điều người dùng thấy.

## Tích hợp FLOW Harness

- Chỉ nhận phiên bản chính 1. Định dạng lạ là lỗi, không coi là "không có luật".
- Harness trả mã thoát 0 cả khi repo chưa khởi tạo, nên FLOW tự kiểm tra trước khi gọi.
- Lệnh lấy tóm tắt của Harness có cập nhật trạng thái cục bộ của nó khi có ghi nhớ khớp, tức không thuần đọc.
- Tóm tắt chỉ chứa ý chính và đường dẫn. Bước sau cần đọc toàn văn luật critical.

## Kế thừa từ các bản thử

Bản thử 0.1 (Rust và Python) và bản thử TypeScript là nguồn ý tưởng, không sao chép mã. Giữ lại: tách tên định danh, lọc phạm vi trước khi xử lý, từ chối chuyển hướng. Đã sửa:

| Vấn đề ở bản 0.1 | Đo được trên một backend 1.422 tệp | Cách xử lý |
|---|---|---|
| Chỉ nhận danh sách đuôi tệp cố định | Không thấy schema cơ sở dữ liệu và tệp cấu hình | Nhận mọi tệp văn bản, giới hạn tệp dữ liệu lớn |
| Cắt đoạn ở 2.400 ký tự | 7.739 trên 215.761 dòng không bao giờ được tìm | Lập chỉ mục trọn dòng |
| Bỏ cả tệp khi có một chuỗi giống bí mật | 14 tệp biến mất | Che đúng dòng đó |
| Benchmark dùng prompt ngắn ở mọi mức context | Không đo được tốc độ đọc prompt dài | Prompt đúng số token yêu cầu |

## Giới hạn đã biết

- Số token là ước lượng theo byte, chưa dùng tokenizer của model. Số thật có thể cao hơn ngân sách khoảng 12%.
- Đoạn mã cắt theo dòng, có thể ngắt giữa hàm.
- Bộ lọc bí mật dựa trên mẫu.
- Tệp ẩn không được đọc, kể cả cấu hình CI trong `.github`. Chúng được đếm là `hidden`.
- Tệp bị `.gitignore` loại và liên kết tượng trưng không được đọc và chưa được đếm.
- `bench` không nhận ra chương trình khác đang dùng GPU, nên số đo có thể thấp hơn thực tế.
