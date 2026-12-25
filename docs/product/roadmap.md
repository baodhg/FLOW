# Lộ trình

Trạng thái: người dùng đã duyệt ngày 2026-12-23. M1 đã qua cổng ngày 2026-12-24, việc kế tiếp là M2. Cùng ngày, người dùng chuyển MCP từ M6 lên M2.5 (REQ-018) và mở mốc W chạy song song M2 (ADR-0014).

Mỗi mốc có cổng đo. Không qua cổng thì dừng lại đổi hướng, không đi tiếp. Các ngưỡng đã duyệt, xem lại sau lần đo đầu tiên.

| Mốc | Kết quả người dùng nhận | Cổng để qua |
|---|---|---|
| M0 Nền | Tìm mã, ghép ngữ cảnh, đo máy | Test và lint sạch trên macOS và Linux |
| M1 Chọn model | Biết model và context nào hợp máy 32 GB | Xem cổng M1 bên dưới |
| M2 Hỏi đáp chỉ đọc | `ask` trả lời kèm `tệp:dòng` | Mọi trích dẫn trỏ tới dòng có thật; 30 câu hỏi có đáp án, đúng từ 80% |
| W Không gian làm việc, chạy song song M2 ([ADR-0014](../decisions/ADR-0014-tauri-desk-workspace.md)) | Desk mở nhiều repo, terminal, nhiều agent trong worktree, soát diff | Xem cổng W bên dưới |
| M2.5 MCP chỉ đọc | Agent và trình soạn thảo tìm mã, lấy ngữ cảnh và xem trạng thái | Hai client độc lập vượt qua cổng M2.5 bên dưới |
| M3 Tìm kiếm tốt hơn | Câu tiếng Việt tìm được mã tiếng Anh | hit@5 từ 14/20 lên ít nhất 17/20 và kiểm lại trên bộ câu hỏi chưa dùng để chỉnh |
| M4 Sửa mã có kiểm soát | Agent đề xuất diff, chạy test, chờ duyệt | Không ghi ngoài worktree, không có mạng, hoàn tác được; qua bộ thử tấn công bằng chỉ dẫn giấu trong mã |
| M5 Tiếp việc từ agent khác | Nhận plan và phần bàn giao để làm tiếp | Tiếp đúng task trên các kịch bản có sẵn |

## Cổng M2

Ngày 25/12/2026, cổng M2 chính thức của `4d3afe3` đạt 37/60, **không đạt**. Tiếp tục thử đọc theo bước (ADR-0011). Các câu đã lộ chỉ dùng phát triển. Cần một lượt đo độc lập để kết luận.

Chốt phiên bản, câu hỏi và đáp án trước khi chấm. Dùng bộ độc lập với bộ tinh chỉnh. Kiểm tra câu trả lời, bằng chứng cho từng ý và vị trí dòng. Khi đo thêm trên kho mã lớn, ghi số tệp thực đọc, phần bị bỏ qua, độ trễ và số câu thiếu bằng chứng. Báo riêng tỉ lệ tìm đúng tệp trong năm kết quả đầu và tỉ lệ trả lời đúng.

## Cổng W

Người dùng mở mốc ngày 2026-12-24. Ngưỡng do agent đề xuất, xem lại sau lần đo đầu tiên. Đo trên máy thật khi Docker và trình soạn thảo đang mở.

| Phép đo | Ngưỡng |
|---|---|
| Dung lượng Desk | Dưới 30 MB |
| `footprint` lúc rảnh, một repo, chưa mở terminal | Dưới 250 MB |
| Từ lúc mở tới khi giao diện dùng được | Dưới 1 giây |
| Bốn agent và ba terminal cùng chạy, đóng Desk | Không còn tiến trình con nào sau 2 giây |
| Agent tạo và dọn worktree | Không ghi ngoài thư mục worktree, cây đang làm không đổi |
| Webview khi đang dùng | Không có yêu cầu mạng nào ra ngoài binary |

### Kết quả, 2026-12-25: đạt

Bản release dựng từ `4767e82`, Apple M6 32 GB, macOS 27.3, cắm điện. Docker Desktop và Orca đang mở, không có container nào chạy. Repo thử rất nhỏ, gồm bốn tệp.

| Phép đo | Kết quả |
|---|---|
| Dung lượng Desk | 15,5 MiB |
| `footprint` lúc rảnh, cộng bốn tiến trình | 97 MB, ba lần đo như nhau |
| Từ lúc mở tới khi có nút bấm được | Trung vị 366 ms trong chín lần; lần đầu ngay sau khi dựng là 1032 ms |
| Đóng Desk khi có bốn agent và ba terminal | Sạch 0,08 giây sau khi Desk thoát |
| Desk bị SIGKILL khi có bốn agent và bốn terminal, thêm tiến trình `nohup` và `setsid` | Sạch sau 0,63 giây |
| Tạo và dọn worktree | Cây đang làm không đổi một byte |
| Webview khi đang dùng | Không thấy socket nào trong năm lần lấy mẫu cách nhau 1 giây |

Tính từ lúc bấm đồng ý đóng, bản này mất 2,55 giây vì dừng agent lần lượt. Bản dừng cùng lúc mất 1,33 giây, đo một lần mỗi bản. Lần mở đầu tiên sau khi dựng vượt 1 giây, chưa đo lần mở nguội có kiểm soát.

Đọc nhánh mỗi giây chưa có ngưỡng. CPU tính theo một nhân, gồm Desk và các tiến trình git nó gọi; agent thử là một tiến trình ngủ.

| Số cây có agent | Nghỉ 60 giây: git mỗi giây, CPU | Mỗi cây commit 5 giây một lần: git mỗi giây, CPU |
|---:|---|---|
| 1 | 0,3 và 0,4% | 12 và 8% |
| 4 | 2,1 và 1,9% | 41 và 26% |
| 8 | 5,1 và 3,6% | 98 và 56% |

## Cổng M2.5

Chỉ bắt đầu triển khai khi M2 có ít nhất 24 câu đúng trong 30 câu và mọi trích dẫn đều hợp lệ. Lịch bắt đầu giao diện sau M2 giữ nguyên (ADR-0010).

1. Dùng ít nhất hai client MCP độc lập. Mỗi client phải gọi được `flow_search`, `flow_context` và `flow_status`. Thử cả phân trang và trường hợp ngắt mạng với client chạy tại máy.
2. Mở hai repo thử có dữ liệu phân biệt. Kiểm tra từng tiến trình chỉ thấy repo được cấp, từ chối đổi repo hoặc chương trình thực thi và thoát khi đóng đầu vào.
3. Đặt dữ liệu giả dễ nhận biết trong mã, luật, ghi nhớ và kế hoạch. Đối chiếu cả ba [mức quyền](../architecture/security.md), kể cả sau khi thu hồi quyền. Kiểm tra kết quả, bản văn bản, lỗi, cảnh báo và log. Phần bị lược bỏ phải được báo mà không để lộ nội dung.

Ghi lại tên và phiên bản client cùng kết quả từng phép thử. Hỏi model qua MCP và bàn giao phiên nằm ngoài cổng này.

## Cổng M1

Đo khi trình soạn thảo và Docker đang mở.

| Phép đo | Ngưỡng |
|---|---|
| Prompt 8K, chưa có cache: token đầu | Dưới 15 giây |
| Lượt sau, dùng lại cache: token đầu | Dưới 3 giây |
| Tốc độ sinh | Trên 20 token/giây |
| Swap tăng thêm | Dưới 500 MB |
| Gọi công cụ đúng định dạng | 95% trên 50 lượt |

Ngưỡng cũ là prompt 16K dưới 20 giây, tức cần đọc trên 800 token/giây. Chip M5 bản thường được cộng đồng đo khoảng 720 token/giây với model 7B, nên ngưỡng đó dễ trượt vì lý do vật lý chứ không phải vì model kém. M6 chưa có số công khai. `bench` đo cả lượt đầu chưa có cache và lượt sau nối tiếp câu trả lời thật.

### Kết quả, 2026-12-24: đạt

Qwen3.5 9B Q4_K_M, llama.cpp b13368, Apple M6 32 GB, cắm điện, context máy chủ 34.000. Docker Desktop và Orca đang mở, không có container nào chạy. Mỗi số 8K là trung vị của ba lượt; đo hai lần cách nhau vài phút.

| Phép đo | Lần 1 | Lần 2 | So với ngưỡng |
|---|---|---|---|
| Prompt 8K, chưa có cache: token đầu | 12,3 giây | 11,1 giây | Đạt |
| Lượt sau, dùng lại cache: token đầu | 0,49 giây | 0,49 giây | Đạt |
| Tốc độ sinh | 23,9 token/giây | 24,0 token/giây | Đạt |
| Swap tăng thêm | 0 MB | 0 MB | Đạt |
| Gọi công cụ đúng định dạng | 50 trên 50 | không đo lại | Đạt |

Phần gọi công cụ đo ngày 2026-12-23, tắt chế độ suy nghĩ, mỗi yêu cầu một lượt. Có 46 trên 50 lượt chọn đúng công cụ và tham số; 4 lượt còn lại đọc tệp trước khi sửa. Chưa đo chuỗi nhiều bước.

Prompt dài hơn, mỗi mức một lượt:

| Prompt | Token đầu | Lượt sau | Tốc độ sinh |
|---|---|---|---|
| 16K | 23,4 giây | 0,55 giây | 22,7 token/giây |
| 32K | 56,2 giây | 0,66 giây | 18,8 token/giây |

### Lựa chọn mặc định

- Model: Qwen3.5 9B Q4_K_M.
- Ngân sách của `context` giữ ở 8.000 token ước lượng. Ngày 25/12/2026, người dùng duyệt tăng riêng `ask` lên 32.000 token vì 7 trong 8 câu thử với 8.000 token chạm trần, có câu từ chối sau hai lượt đọc. Dùng tám đoạn mỗi lần tìm và máy chủ 34.000 token. Có thể chờ lâu hơn. Hai lượt chấm độc lập trên 60 câu đã lộ của `2ed209f` cho 51 và 50 câu đạt, 107/107 trích dẫn khớp. Đây là số đo phát triển.
- Cơ sở chọn ngân sách `context` ban đầu. Trên sáu gói thử khoảng 12.000 token, số token thật lệch từ thấp hơn 13% tới cao hơn 12%, nên mức này vẫn dưới 15 giây. Người dùng tăng bằng `--budget` khi chấp nhận chờ lâu hơn.
- Phần nặng là lượt đầu. Hỏi tiếp trên cùng ngữ cảnh gần như không phải chờ, nên `ask` cần giữ nguyên phần đầu của prompt giữa các lượt.

Ngày 2026-12-23 đo khi có trò chơi dùng chung GPU, tốc độ sinh chỉ còn 11,4 token/giây và token đầu 18,9 giây. Ứng dụng nặng đồ hoạ làm FLOW chậm khoảng một nửa.

Thứ tự đo:

1. Qwen3.5 9B Q4_K_M, 5,68 GB.
2. Qwen3.6 35B-A3B Q3_K_M, 16,6 GB, chỉ khi bản 9B trượt phần gọi công cụ.

Bản Q4 của 35B-A3B nặng 22 GB nên không để đủ chỗ cho môi trường phát triển.

Điều kiện an toàn của M4 nằm ở [tài liệu an toàn](../architecture/security.md).

## Giao diện

[Thiết kế](design.md) đã duyệt. Desk bằng Tauri làm ngay trong mốc W (REQ-023, ADR-0014). `flow-local ui` trên localhost (REQ-022) vẫn bắt đầu sau khi M2 qua cổng. Trang giới thiệu (REQ-024) đi cùng lần giới thiệu rộng sau M2.

## Để sau

Code graph, fine-tune, nhiều model cùng lúc và lõi dùng chung cho sản phẩm khác. Mỗi thứ chờ một nhu cầu đo được.
