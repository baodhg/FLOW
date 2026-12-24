# Kiến trúc

## Các tầng

```
4 Giao diện   main · commands
3 Đầu ra      output
2 Khả năng    ask · scope · retrieval · search · definitions · context · bench · page
1 Nguồn       workspace · harness · runtime · machine
0 Nền         error · process · text
```

Một module chỉ được dùng tầng thấp hơn hoặc cùng tầng, và không được tạo vòng. Bảng dưới phải khớp với mã; `tests/docs.rs` kiểm cả ba điều này.

| Module | Tầng | Việc | Dùng |
|---|---|---|---|
| `main` | 4 giao diện | Đọc tham số, in kết quả, chọn mã thoát | `error`, `output` |
| `commands` | 4 giao diện | Mỗi lệnh gọi lõi và soạn kết quả | `ask`, `bench`, `context`, `error`, `harness`, `machine`, `output`, `page`, `runtime`, `search`, `workspace` |
| `output` | 3 đầu ra | Lớp bọc JSON, metadata, cảnh báo, schema | `ask`, `bench`, `context`, `error`, `harness`, `machine`, `page`, `runtime`, `search`, `workspace` |
| `ask` | 2 khả năng | Hỏi model và kiểm từng trích dẫn | `context`, `definitions`, `error`, `harness`, `retrieval`, `runtime`, `scope`, `search`, `text`, `workspace` |
| `bench` | 2 khả năng | Đo tốc độ với prompt lấy từ mã thật | `error`, `machine`, `runtime`, `workspace` |
| `context` | 2 khả năng | Ghép luật và mã trong ngân sách token | `error`, `harness`, `search`, `text` |
| `definitions` | 2 khả năng | Kèm dòng định nghĩa của hằng số được nhắc trong đoạn tìm thấy | `search`, `workspace` |
| `scope` | 2 khả năng | Nhận diện hàm và phạm vi khai báo | `error`, `search`, `workspace` |
| `retrieval` | 2 khả năng | Hợp nhất thứ hạng và chọn đoạn theo ngữ nghĩa | `error`, `runtime`, `search`, `text`, `workspace` |
| `search` | 2 khả năng | Cắt đoạn theo dòng, xếp hạng BM25 | `error`, `page`, `text`, `workspace` |
| `page` | 2 khả năng | Con trỏ phân trang | `error`, `workspace` |
| `harness` | 1 nguồn | Luật, plan, ghi nhớ từ FLOW Harness (tuỳ chọn) | `process`, `workspace` |
| `machine` | 1 nguồn | Chip, RAM, swap, runtime đã cài | `process` |
| `runtime` | 1 nguồn | Gọi llama-server trên loopback | `error`, `workspace` |
| `workspace` | 1 nguồn | Đọc tệp, bỏ tệp bí mật, che dòng bí mật | `error` |
| `error` | 0 nền | Mã lỗi và gợi ý dùng chung | không |
| `process` | 0 nền | Chạy chương trình khác có giới hạn thời gian | không |
| `text` | 0 nền | Tách từ, bỏ dấu, ước lượng token | không |

Một crate, một binary. Chỉ `main` được in ra màn hình. Mỗi loại dữ liệu ngoài có đúng một cửa vào ở tầng nguồn: tệp qua `workspace`, model qua `runtime`, Harness qua `harness`, phần cứng qua `machine`.

## Truy xuất cho hỏi đáp

Trong tệp TypeScript, JavaScript và Rust, FLOW tìm khai báo hàm trên một dòng và dấu đóng cùng mức thụt lề trong tối đa 96 dòng, kèm tên lớp, mô-đun hoặc khối impl nếu nhận ra. Đây là phép ước lượng, có thể bỏ sót khai báo nhiều dòng, hàm lồng nhau hoặc tên trùng. Nếu tên có dấu gạch dưới hoặc chữ hoa sau ký tự đầu khớp duy nhất một hàm, FLOW bỏ lượt mở rộng và ưu tiên toàn hàm nếu chiếm dưới nửa ngân sách. Các trường hợp khác vẫn dùng đoạn theo dòng.

Khi đối chiếu, FLOW gửi kèm phạm vi nhận ra ở mỗi trích dẫn. Model đối chiếu tên hàm và nội dung trích dẫn với câu hỏi. Phạm vi ước lượng không tự loại ý.

1. Nếu chưa xác định được hàm đích và câu hỏi chứa chữ cái ngoài ASCII, có ít nhất hai từ gợi ý tiếng Việt không dấu khác nhau hoặc kho có hơn 12 tệp đọc được với câu hỏi dưới bốn từ khoá, model tại máy đề nghị tối đa sáu cụm từ tiếng Anh, mỗi cụm tối đa 40 ký tự. `ask` giữ câu hỏi gốc và tìm BM25 riêng cho từng truy vấn (gốc và mở rộng). Hai danh sách được hợp nhất theo tổng điểm `1 / (10 + thứ hạng)`, tính từ hạng 1. Đoạn xuất hiện trong cả hai nhận điểm từ cả hai. Các đoạn chồng nhau sau hợp nhất được gộp đủ dòng theo vị trí xếp hạng tốt nhất. Sau đó, riêng `ask` nối đoạn chồng lấn đã bị bộ lọc loại vào kết quả cùng tệp nếu điểm đạt ít nhất một nửa điểm của kết quả đó trong cùng truy vấn. Khoảng sau khi nối dài tối đa 72 dòng, không chiếm thêm chỗ và không lặp dòng của kết quả khác. Khoảng đã dài hơn do hợp nhất thì giữ nguyên. Đoạn còn dòng chưa nối được, vì điểm thấp hoặc vượt trần, được cộng vào cảnh báo `results_capped`. Cảnh báo giới hạn hai đoạn mỗi tệp đếm số lượt bỏ qua theo từng truy vấn, có thể đếm một đoạn nhiều lần.
2. Khi số ứng viên vượt giới hạn và còn đủ ngân sách, model xếp hạng theo nghĩa dựa trên câu hỏi, đường dẫn và một dòng đại diện cho mỗi đoạn. Dòng có nhiều từ truy vấn khác nhau nhất được lấy tối đa 120 ký tự. Model có thể ưu tiên tối đa năm trong 24 đoạn, số thứ tự lặp chỉ tính lần đầu, các đoạn khác giữ thứ tự hợp nhất. Khi giới hạn từ 24 trở lên hoặc không đủ chỗ cho nhiều ứng viên hơn giới hạn, dùng thứ tự hợp nhất. Không có chỉ mục vector trên đĩa.
3. Khi mở rộng truy vấn, model còn dịch cụm danh từ nghiệp vụ và đề nghị tên thành phần triển khai bằng tiếng Anh, mỗi cụm tối đa 40 ký tự. FLOW ghi cả hai cùng các cụm đã tìm và thử khớp cụm nghiệp vụ trước. Nếu có ít nhất hai từ khoá phân biệt sau chuẩn hoá và có đường dẫn chứa đủ các từ, FLOW ưu tiên một đoạn từ tệp khớp sau bước xếp hạng. Nếu đường dẫn không khớp, FLOW đưa tên đã dịch và kết quả so khớp cho model đối chiếu với câu hỏi gốc. Tên dịch sai không tự loại bằng chứng và không giới hạn tập tệp khi tìm lại. Khi không xác định được thành phần, FLOW giữ cách tìm rộng.
4. Sau khi lấy từng khoảng dòng từ nguồn đã hiển thị, FLOW hỏi model một lượt riêng để đối chiếu từng ý với câu hỏi và các dòng đã kiểm. Model nêu lý do ngắn theo thứ tự các ý trước khi kết luận. FLOW chỉ sử dụng kết luận để phân loại. Ý thiếu căn cứ được đưa vào `unverified`. Nếu không còn ý nào, kết quả là `insufficient`. Model có thể đánh giá sai, người dùng cần đọc bằng chứng. Các lần gọi model được tính trong `timings`.

Theo ADR-0011, model chọn nguồn và khoảng tối đa 24 dòng. FLOW chỉ lấy nội dung đã lọc trong đoạn thực sự đưa cho model. Khoảng không hợp lệ bị loại. Nếu chỉ còn một trích dẫn mở đầu bằng decorator HTTP, FLOW tìm thêm tiền tố @Controller duy nhất phía trên trong cùng đoạn đã đọc. Model kiểm ý dựa trên các dòng thực này. Đây là ước lượng theo văn bản, không phân tích đầy đủ cú pháp.

FLOW dành ngân sách cho các đoạn gốc và định nghĩa trước. Với đoạn dài hơn tám dòng, nếu còn đủ chỗ thì lấy thêm tối đa tám dòng mỗi phía từ nội dung đã che bí mật. Trích dẫn dùng vị trí thực trong tệp. Nếu mọi ý bị loại do vị trí bằng chứng, FLOW cho chọn lại một lần trên cùng ngữ cảnh với mã lỗi. Khi hết ý vì nguyên nhân khác, kể cả khi bản nháp rỗng, FLOW tìm thêm một lượt bằng truy vấn cũ nếu không có từ bổ sung. Hai cách dùng chung một lượt dự phòng. Lượt tìm thêm loại các đoạn đã được đọc trọn vẹn, kể cả những dòng lấy thêm ở mép đoạn (ADR-0011). Nếu nhiều tệp có cùng đường dẫn sau chuẩn hoá, `ask` báo lỗi trước khi trích dẫn. Các lệnh `search` và `context` không gọi model.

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
