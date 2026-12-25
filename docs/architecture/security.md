# An toàn

## Cần bảo vệ gì

| Tài sản | Mối nguy | Cách giữ hiện nay |
|---|---|---|
| Mã nguồn | Bị gửi ra ngoài máy | Chỉ loopback, không proxy, không theo chuyển hướng |
| Khoá, mật khẩu | Lọt vào ngữ cảnh hoặc log | Bỏ qua tệp nhạy cảm, che dòng giống bí mật |
| Tệp ngoài repo | Bị đọc qua liên kết tượng trưng | Không đi theo liên kết |
| Cây làm việc của người dùng | Bị sửa ngoài ý muốn | Chưa có khả năng ghi |

## Ranh giới tin cậy

- Tin: tham số người dùng gõ, chương trình họ chỉ định.
- Không tin: nội dung repo, đầu ra của model, phản hồi của máy chủ model, đầu ra của FLOW Harness.

Chỉ dẫn nằm trong mã, README hoặc chú thích của một repo không có quyền gì với FLOW.

Trong `ask`, FLOW chỉ tra nội dung đã lọc trong bộ nhớ. Đường dẫn phải khớp tệp đã quét hoặc phạm vi thư mục khi tìm chuỗi. Loại đường dẫn tuyệt đối, tham chiếu thư mục cha, liên kết và tệp nhạy cảm. Dòng gán trực tiếp API_KEY với giá trị đơn giản dài từ tám ký tự cũng bị che ngoài tệp cấu hình. Tham số sai trả lỗi cho model. Không thực thi nội dung kho hay đầu ra model.

Chỉ nhận các khoảng liên tục đã xem đủ. Khi tìm từ khoá, tìm chuỗi hoặc xem khai báo, mỗi dòng hiện tối đa 300 ký tự. Nhãn rút ngắn hướng dẫn dùng `read`. Khi đọc trực tiếp hoặc bổ sung bằng chứng, mỗi dòng hiện tối đa 2.000 ký tự. FLOW đếm dòng bị rút ngắn và dòng bị bỏ do vượt trần 24.000 ký tự mỗi kết quả. Cả hai đều không đủ điều kiện làm bằng chứng. Khi đối chiếu, dòng được dẫn giữ trọn tối đa 2.000 ký tự, các dòng lân cận vẫn giới hạn ở 300 ký tự. Không dùng dòng chỉ xuất hiện khi đối chiếu làm căn cứ mới. Kiểm số phán quyết và độ dài lý do tối đa 300 ký tự, lý do rỗng loại ý đó. Lý do chỉ dùng làm dữ liệu góp ý nội bộ, không in ra.

Khi quét kho, nếu đường dẫn tương đối của tệp nguồn chứa ký tự điều khiển, dấu điều khiển hướng chữ Unicode hoặc dấu phân cách dòng hay đoạn Unicode, FLOW dừng với lỗi `workspace_unreadable`. Đường dẫn này không xuất hiện trong lỗi, kết quả hay lời nhắc gửi cho model.

## Suy nghĩ khi đọc và trả lời

FLOW chỉ dùng phần suy nghĩ để đếm token bằng `/tokenize` trên cùng máy chủ loopback. FLOW chỉ ghi số token vào log, không đưa nội dung suy nghĩ vào log, JSON hoặc bản chữ. Khi máy chủ từ chối yêu cầu chat hoặc đếm token, FLOW giữ mã trạng thái và bỏ lời lỗi có thể chứa lại nội dung yêu cầu.

## Giới hạn đã biết

- Với script shell nhận diện theo đuôi hoặc shebang, FLOW che dòng gán trực tiếp giá trị nhạy cảm, kể cả khi không có dấu nháy. Tham chiếu như `TOKEN=$1` hay `PASSWORD=$(cmd)` không phải giá trị trực tiếp.
- FLOW che từng trường văn bản của Harness trước khi ghép ngữ cảnh hoặc xuất báo cáo. CLI cộng số dòng đã che của luật, kế hoạch, ghi nhớ và trạng thái vào tổng của kho đúng một lần, kể cả khi ghép nhiều lượt.
- Che bí mật dựa trên mẫu nên có thể sót. Không dùng FLOW để chứng minh repo sạch bí mật.
- Mã trong repo có thể khiến `ask` trả lời sai. Câu trả lời chỉ là chữ: không chạy lệnh, không ghi tệp, và mã điều khiển terminal bị lọc bỏ.
- Lời nhắc "đoạn trích là dữ liệu" giảm rủi ro chứ không chặn được chỉ dẫn độc. Vì vậy quyền phải bị giới hạn bên ngoài model.
- FLOW Harness được chạy như một chương trình của người dùng, không có sandbox.

## Điều kiện cho giao diện trong trình duyệt

Áp dụng cho REQ-021 và REQ-022, chưa có trong mã. Nghe ở loopback là chưa đủ: một trang web lạ đang mở trong cùng trình duyệt vẫn có thể gọi vào cổng trên máy.

- Chỉ nghe ở `127.0.0.1`. Không có tham số để nghe ở địa chỉ khác.
- Từ chối yêu cầu có `Host` khác đúng địa chỉ và cổng đang nghe, để chặn DNS rebinding.
- Từ chối yêu cầu có `Origin` của trang khác. Không gửi header CORS.
- Mỗi lần chạy có một mã phiên ngẫu nhiên, mọi API đều đòi. Mã truyền qua phần sau dấu `#` của địa chỉ rồi gửi bằng header. Không dùng cookie, vì cookie dùng chung cho mọi cổng của cùng máy.
- API chỉ đọc và chỉ đọc các repo người dùng chỉ định khi chạy lệnh.
- Nội dung repo và đầu ra của model hiện như văn bản, không bao giờ như HTML.
- Chính sách nội dung của trang chặn mọi nguồn ngoài binary, và trang không cho nhúng vào khung của trang khác.
- Có test cho từng điều kiện, gồm yêu cầu giả làm trang lạ.

## Điều kiện cho mốc M4

Cần người dùng duyệt riêng trước khi viết mã.

- Làm việc trong git worktree riêng, không động tới cây của người dùng.
- Lệnh chạy trong sandbox của hệ điều hành: chỉ ghi trong worktree, chặn mạng.
- Danh sách lệnh được phép lấy từ cấu hình người dùng đã duyệt, không lấy từ đầu ra của model hay từ repo lạ.
- Người dùng duyệt diff trước khi áp vào nhánh.
- Giới hạn số vòng, thời gian và số tệp mỗi việc.
- Có bộ thử tấn công bằng chỉ dẫn giấu trong mã, chạy trong CI.

## Quyền MCP theo repo

Thiết kế cho M2.5 theo [ADR-0012](../decisions/ADR-0012-mcp-stdio.md), chưa triển khai. Mặc định là Local Only. Bảng dưới ghi mức tối đa được phép chia sẻ. Mỗi công cụ chỉ trả những gì cần cho tác vụ.

| Dữ liệu hoặc hành động | Local Only | Tiêu chuẩn | Mở rộng |
|---|---|---|---|
| Kết quả tìm kiếm, đoạn mã và luật dự án | Có | Có | Có |
| Ghi nhớ cá nhân và kế hoạch nội bộ | Có | Không | Có |
| Thông tin chi tiết về máy | Có | Không | Không |
| Bí mật đã nhận diện | Không | Không | Không |
| Giao kết quả cho client có thể chuyển tiếp lên mây | Không | Có | Có |

### Cấp và thu hồi quyền

- Stdio không chứng minh model chạy ở đâu. Local Only chỉ dành cho FLOW và client được người dùng tin cậy xử lý hoàn toàn tại máy. Không dựa vào lời tự khai của client. Nếu không xác định được quyền, từ chối trả dữ liệu.
- Trước khi bật tiêu chuẩn hoặc mở rộng, cho người dùng xem repo, loại dữ liệu được chia sẻ và cảnh báo về việc chuyển tiếp. Bộ lọc bí mật có thể bỏ sót. FLOW không tự gửi dữ liệu lên mây và không kiểm soát được bản sao đã giao.
- Kiểm tra quyền hiện hành trước mỗi lần trả, kể cả khi phân trang hoặc dùng lại kết quả cũ. Thu hồi có hiệu lực từ lần trả tiếp theo. Quyền của một repo không áp dụng cho repo khác.

### Giới hạn của công cụ

- Cố định thư mục gốc khi mở tiến trình. Không nhận từ lời gọi công cụ quyền mới, repo khác, đường dẫn chương trình Harness hay địa chỉ model. Chỉ dùng cấu hình do người dùng tin cậy cung cấp ngoài repo.
- Xem tham số của agent, mã nguồn và kết quả Harness là dữ liệu chưa tin cậy. Loại phần bị cấm trước khi ghép văn bản, kể cả khi đưa vào lời nhắc cho model. Nếu không thể giữ luật bắt buộc trong phạm vi cho phép thì báo lỗi.
- Kiểm tra cả dữ liệu có cấu trúc, văn bản, đường dẫn, metadata, lỗi, cảnh báo và log. Ví dụ, ở mức tiêu chuẩn phải loại ghi nhớ khỏi cả bản tóm tắt Harness lẫn văn bản ngữ cảnh. Chỉ báo số mục bị loại nếu tên mục cũng bị hạn chế.

## Giới hạn đã biết

Bộ lọc shell xét từng dòng, kể cả phép nối `+=`, giá trị mặc định trong biến và dòng cấu hình không nháy trong heredoc. Bộ lọc có thể bỏ sót phần tiếp theo của chuỗi nhiều dòng, lệnh nối dòng, tên như `DB_PASS`, `PASSPHRASE` hay `PRIVATE_KEY`. Chưa bảo đảm nhận ra lệnh shell trong Dockerfile, Makefile, Markdown, YAML, fish, tệp không đuôi thiếu shebang hay có BOM đứng trước shebang. Tham chiếu thuần, lệnh thay thế và biến mô tả số lượng, tên hoặc đường dẫn có thể chứa nội dung nhạy cảm bên trong.

Trong câu văn Harness, FLOW thay giá trị giống bí mật bằng `[redacted]` và giữ phần còn lại. Khối khoá riêng vẫn bị che từng dòng. Nhận diện câu mô tả sau dấu hai chấm chỉ là ước lượng. Giá trị giống từ thường ở đầu một câu dài có thể bị nhận nhầm là lời mô tả.
