# Lộ trình

**M3 đã qua cổng ngày 26/12/2026.** Trên bộ kín thứ ba, bản `2074c28` tìm đúng tệp trong năm đoạn đầu ở 10/20 câu ngay lượt đầu và [17/20 câu sau tối đa ba lượt](#kết-quả-cổng-m3-theo-cách-đo-tối-đa-3-lần-tìm-26122026-đạt). Ngày 31/12/2026, bản `45a04692` đạt [36/40 trên bộ kín thứ tư](#kiểm-lại-cổng-m3-trên-bộ-kín-thứ-tư-31122026-đạt), ngưỡng 34/40, với 24/40 ngay lượt đầu.

M1 đã qua cổng ngày 24/12/2026, W ngày 25/12/2026, M2 và M2.5 ngày 26/12/2026. Lộ trình được duyệt ngày 23/12/2026. Ngày 24/12/2026, người dùng chuyển MCP từ M6 lên M2.5 (REQ-018) và mở mốc W chạy song song M2 (ADR-0014).

Mỗi mốc có cổng đo. Không qua cổng thì dừng lại đổi hướng, không đi tiếp. Các ngưỡng đã duyệt, xem lại sau lần đo đầu tiên.

| Mốc | Kết quả người dùng nhận | Cổng để qua |
|---|---|---|
| M0 Nền | Tìm mã, ghép ngữ cảnh, đo máy | Test và lint sạch trên macOS và Linux |
| M1 Chọn model | Biết model và context nào hợp máy 32 GB | Xem cổng M1 bên dưới |
| M2 Hỏi đáp chỉ đọc | `ask` trả lời kèm `tệp:dòng` | Mọi trích dẫn trỏ tới dòng có thật; 30 câu hỏi có đáp án, đúng từ 80% |
| W Không gian làm việc, chạy song song M2 ([ADR-0014](../decisions/ADR-0014-tauri-desk-workspace.md)) | Desk mở nhiều repo, terminal, nhiều agent trong worktree, soát diff | Xem cổng W bên dưới |
| M2.5 MCP chỉ đọc | Agent và trình soạn thảo tìm mã, lấy ngữ cảnh và xem trạng thái | Hai client độc lập vượt qua cổng M2.5 bên dưới |
| M3 Tìm kiếm tốt hơn | Câu tiếng Việt tìm được mã tiếng Anh | hit@5 qua tối đa 3 lần tìm do model tại máy tự viết truy vấn, ít nhất 17/20 trên bộ câu kín chưa dùng. Xem [cách đo](#cách-đo-cổng-m3-tối-đa-3-lần-tìm-26122026) |
| M4 Agent tại máy có sandbox ([ADR-0025](../decisions/ADR-0025-local-agents-in-sandbox.md)) | Desk chạy agent dùng model tại máy qua adapter; mọi agent nằm trong sandbox, chỉ ghi trong worktree | Agent tại máy làm xong ít nhất 6/10 việc nhỏ có test trong bộ kín; không ghi ngoài worktree và thư mục đã khai báo, agent tại máy không ra mạng ngoài loopback; qua bộ thử chỉ dẫn độc trong mã |
| M5 Tiếp việc từ agent khác | Nhận plan và phần bàn giao để làm tiếp | Tiếp đúng task trên các kịch bản có sẵn |

Ngày 26/12/2026, người dùng duyệt mở sớm riêng phần lưu bản bàn giao của M5 theo [ADR-0019](../decisions/ADR-0019-handoff-checkpoints.md). Cùng ngày, người dùng duyệt mở sớm P4 cho phép giao việc thủ công từ bản bàn giao giữa các phiên Claude và Codex trong Desk theo [ADR-0022](../decisions/ADR-0022-desk-handoff.md). Trước khi gộp, thử mỗi chiều một lần trong Desk với repo tạm. Các cổng M3, M4 và việc tiếp quản tự động vẫn giữ nguyên.

## Cổng M2

Chốt phiên bản, câu hỏi và đáp án trước khi chấm. Dùng bộ độc lập với bộ tinh chỉnh. Kiểm tra câu trả lời, bằng chứng cho từng ý và vị trí dòng. Khi đo thêm trên kho mã lớn, ghi số tệp thực đọc, phần bị bỏ qua, độ trễ và số câu thiếu bằng chứng. Báo riêng tỉ lệ tìm đúng tệp trong năm kết quả đầu và tỉ lệ trả lời đúng.

### Kết quả, 2026-12-26: đạt

Bản `7ec47e2` với Qwen3.6 35B-A3B UD-IQ4_XS, cấu hình mặc định, đúng 51 trong 60 câu. Đề, đáp án, ghi chú chấm, binary và model được khoá bằng SHA-256 trước khi chạy. Hai phiên agent soạn câu hỏi, hai phiên khác trả lời độc lập để tìm câu mơ hồ. Hai agent chấm riêng cho cùng kết quả ở cả 60 câu.

| Phép đo | Kết quả |
|---|---|
| netverse3d, kho lớn 1.843 tệp | 12/15 |
| my-portfolio | 13/15 |
| axum 0.8.9 | 13/15 |
| h2 0.4.17 | 13/15 |
| Câu tiếng Việt, câu tiếng Anh | 24/30, 27/30 |
| Trích dẫn khớp nguyên văn | 116/116 |
| Câu không có đáp án được từ chối đúng | 8/8 |
| Câu có đáp án bị từ chối | 1/52 |
| Thời gian mỗi câu | Trung vị 49 giây, p95 146 giây, lâu nhất 150 giây |

Trong chín câu trượt có năm câu kết luận sai dù trích dẫn có thật, ba câu nêu quy tắc nhưng không đi tới đáp án và một câu từ chối. Trích dẫn đúng chỗ không bảo đảm kết luận đúng.

Trước khi khoá đề, tám câu được làm rõ và bảy câu bỏ bớt ý chấm không được hỏi. Chấm bảy câu này theo ý gốc thì thấp nhất là 50/60. Tám câu làm rõ chưa được trả lời độc lập lại. Lượt này không đo riêng tỉ lệ tìm đúng tệp trong năm kết quả đầu.

Lượt chính thức trước đó, ngày 2026-12-25, dùng bản `4d3afe3` với Qwen3.5 9B và đạt 37/60, không qua cổng. Hai lượt khác nhau cả cách đọc mã, model và bộ câu hỏi nên không tách được phần đóng góp của từng thứ. Cả hai bộ câu đã lộ, chỉ còn dùng để phát triển.

### Kiểm lại 30 câu đã dùng khi phát triển, 26/12/2026

Chạy [phép chấm hỏi đáp](../../tests/ask_eval.rs) trên [bộ 30 câu](../../evals/ask.json) với mã CLI debug từ `874f8fa`, Qwen3.6 35B-A3B UD-IQ4_XS, llama.cpp b13368, context 34.000, một luồng yêu cầu và `--cache-ram 0`. Đặt `FLOW_EVAL_ROOT` tới thư mục chứa ba bản sao repo rồi chạy `cargo test --locked -p flow-local --test ask_eval -- --ignored --nocapture`.

| Chỉ số | Kết quả |
|---|---|
| Trả lời khớp mẫu nội dung | 26/26 |
| Có trích dẫn từ tệp mong đợi | 26/26 |
| Trích dẫn khớp nội dung và phạm vi dòng | 50/50 |
| Từ chối đúng khi thiếu bằng chứng | 4/4 |
| Đạt cả điều kiện của từng câu | 30/30 |

Kiểm lại cùng đầu ra bằng mẫu cũ và mẫu có thêm điều kiện loại câu đảo nghĩa về giới hạn kích thước, cả hai đều đạt 30/30. Bộ chấm cũng đã loại được trích dẫn có dòng kết thúc vượt cuối tệp. Việc khớp biểu thức chính quy chưa xác minh mọi suy luận. Bộ câu đã lộ nên không thay thế lượt chấm độc lập 51/60.

### Quét đồng thời và huỷ giữa chừng, 26/12/2026

Đo riêng [Workspace](../../tests/workspace.rs) trên macOS arm64 debug từ `874f8fa`. Mỗi worker quét cùng cây tạm. Mỗi tệp Rust có một hàm rỗng đánh số, 1.000 tệp mỗi thư mục. Chạy riêng hai tiến trình cho quét và huỷ. Độ trễ huỷ tính từ lúc nhận tệp đầu tiên và đặt cờ tới khi hàm quét trả về, kiểm số tệp nhỏ hơn toàn bộ cây.

Cột đầu tiên của mỗi phép đo là giá trị lớn nhất ở vòng đầu của tiến trình mới, không xóa cache hệ điều hành. Hai cột sau lấy hạng làm tròn lên trên các vòng tiếp theo. Cột RSS ghi đỉnh bộ nhớ của cả tiến trình theo `/usr/bin/time -l`. Tất cả thời gian tính bằng ms. Số mẫu mỗi chế độ là 100 khi có một hoặc bốn worker, 104 khi có tám worker.

| Tệp | Worker | Quét đầu | p95 | p99 | RSS quét (MiB) | Huỷ đầu | p95 | p99 | RSS huỷ (MiB) |
|---|---|---|---|---|---|---|---|---|---|
| 1000 | 1 | 42,07 | 12,99 | 13,16 | 11,6 | 0,10 | 0,44 | 0,44 | 10,6 |
| 1000 | 4 | 53,87 | 25,33 | 26,45 | 16,3 | 1,10 | 1,57 | 1,62 | 14,4 |
| 1000 | 8 | 74,29 | 45,87 | 46,48 | 21,5 | 1,93 | 1,80 | 1,91 | 18,9 |
| 10000 | 1 | 89,85 | 62,68 | 64,04 | 18,4 | 0,12 | 1,59 | 1,61 | 11,3 |
| 10000 | 4 | 240,64 | 214,22 | 216,19 | 42,9 | 4,69 | 5,48 | 6,47 | 20,4 |
| 10000 | 8 | 449,61 | 422,11 | 424,14 | 74,0 | 10,57 | 14,11 | 15,38 | 28,3 |
| 50000 | 1 | 339,61 | 302,57 | 306,01 | 35,1 | 1,64 | 0,81 | 1,52 | 11,1 |
| 50000 | 4 | 1112,95 | 1105,66 | 1108,10 | 97,6 | 5,89 | 6,95 | 8,62 | 27,0 |
| 50000 | 8 | 2167,45 | 2160,84 | 2170,87 | 178,2 | 14,79 | 18,64 | 21,94 | 37,2 |
| 100000 | 1 | 652,97 | 611,80 | 619,70 | 233,3 | 1,61 | 1,87 | 2,42 | 11,7 |
| 100000 | 4 | 2229,05 | 2232,28 | 2270,29 | 326,2 | 8,95 | 7,12 | 9,23 | 24,8 |
| 100000 | 8 | 4390,10 | 4408,77 | 4443,99 | 436,3 | 18,57 | 15,24 | 20,87 | 37,7 |

Để chạy lại, đặt `FLOW_SCAN_ROOT` trỏ tới cây tạm, `FLOW_SCAN_FILES` bằng số tệp, `FLOW_SCAN_WORKERS` bằng số worker, `FLOW_SCAN_MODE` bằng `scan` hoặc `cancel`, `FLOW_SCAN_ROUNDS` lần lượt 101, 26, 14 cho 1, 4, 8 worker. Chạy `cargo test --locked -p flow-local --test workspace -- --ignored --exact đo_quét_song_song_và_huỷ_giữa_chừng --nocapture`.

Đây là đường cơ sở của Core. Thay đổi Desk chỉ giữ đúng quyền huỷ khi trùng mã truy vấn và bỏ qua bước kế tiếp sau khi huỷ. Không thay thuật toán quét, không thêm cache và chưa có phép so trước sau cho toàn bộ thao tác hỏi đáp.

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

Đo lại dung lượng ngày 2026-12-26, cùng máy, cùng lệnh `cargo tauri build --bundles app -- --locked`, đo gói `.app` bằng `du -sk`:

| Bản | Gói `.app` | Ghi chú |
|---|---|---|
| `4767e82` dựng lại | 15.848 KiB (15,48 MiB) | Khớp số đo ngày 2026-12-25 |
| `e2538ee` | 20.032 KiB (19,56 MiB) | Mã máy tăng 2,1 MiB vì tính năng mới, bảng ký hiệu tăng 1,2 MiB, giao diện nhúng tăng 0,26 MiB |
| `8aafb84` với `strip = true` | 14.732 KiB (14,39 MiB) | Bản release bỏ bảng ký hiệu; backtrace khi panic chỉ còn địa chỉ. Người dùng chốt ngày 2026-12-26 |

Tính từ lúc bấm đồng ý đóng, bản này mất 2,55 giây vì dừng agent lần lượt. Bản dừng cùng lúc mất 1,33 giây, đo một lần mỗi bản. Lần mở đầu tiên sau khi dựng vượt 1 giây, chưa đo lần mở nguội có kiểm soát.

Đọc nhánh mỗi giây chưa có ngưỡng. CPU tính theo một nhân, gồm Desk và các tiến trình git nó gọi; agent thử là một tiến trình ngủ.

| Số cây có agent | Nghỉ 60 giây: git mỗi giây, CPU | Mỗi cây commit 5 giây một lần: git mỗi giây, CPU |
|---:|---|---|
| 1 | 0,3 và 0,4% | 12 và 8% |
| 4 | 2,1 và 1,9% | 41 và 26% |
| 8 | 5,1 và 3,6% | 98 và 56% |

### Đo Git và độ trễ nhận commit qua IPC, 2026-12-26

Đo trên macOS arm64, bản debug từ `874f8fa` có thêm phép đo trong `desk/tests/workspace.rs`. Mỗi phiên chạy shell giả chờ nhập trong worktree riêng của cùng một repo tạm. Mỗi lượt nghỉ 60 giây rồi thêm một commit mỗi cây mỗi 5 giây trong 60 giây. Ba vòng theo thứ tự 1, 4, 8 cây. Mỗi ô ghi ba lượt theo thứ tự chạy.

| Cây | Git/giây khi nghỉ | Git/giây khi commit | p95 mỗi lượt (ms) | CPU cả lượt (giây) |
|---|---|---|---|---|
| 1 | 0,10 / 0,10 / 0,10 | 3,70 / 3,70 / 3,70 | 1326 / 1294 / 1296 | 3,35 / 3,35 / 3,35 |
| 4 | 0,77 / 0,77 / 0,95 | 14,80 / 14,80 / 14,80 | 1260 / 1200 / 1243 | 10,64 / 10,15 / 10,43 |
| 8 | 1,72 / 1,80 / 1,75 | 29,59 / 29,59 / 29,59 | 1272 / 1237 / 1192 | 18,85 / 18,66 / 18,70 |

Dựng bằng `cargo test --locked -p flow-desk --test workspace --no-run`. Đặt `FLOW_BENCH_AGENTS` bằng số cây, `GIT_TRACE2_EVENT` là đường dẫn tuyệt đối tới tệp tạm trống, chạy binary test vừa dựng với `--ignored --exact đo_độ_trễ_nhận_commit_trên_nhiều_worktree --nocapture`. Chỉ đếm sự kiện `start` có tham số `--attr-source=…`, `--git-common-dir` hoặc `config` giữa các mốc `idle`, `active`, `finished`. Cách lọc này loại lệnh tạo commit và kiểm HEAD của phép đo, không so trực tiếp với bảng cũ. Không dùng Trace2 trên repo cá nhân vì nhật ký chứa tham số Git.

Độ trễ tính từ lúc lệnh commit trả về đến lần đầu kênh theo dõi nhánh nhận đúng đường dẫn và HEAD. Mỗi lượt có 12 mẫu mỗi cây, p95 lấy hạng làm tròn lên. Phép đo thất bại khi thiếu commit hoặc không giữ được chu kỳ 5 giây. Kiểm ID, trạng thái sống và mã thoát trước hai pha và cuối lượt. Kiểm cặp sự kiện version và start theo ID Git, cùng số lệnh diff có đối số `--name-status` bằng số commit. Đủ 468 mẫu. CPU là tổng thời gian người dùng và hệ thống của tiến trình con theo `getrusage(RUSAGE_CHILDREN)` sau khi chờ test thoát, gồm cả dựng và dọn dữ liệu. Đo xác nhận từ 16:27 sau khi tách tải. Cứ hai giây kiểm tra tiến trình biên dịch, chấm model và tải của máy chủ model. Không ghi nhận lượt nào trùng các tải này. Việc lấy mẫu có thể bỏ sót tiến trình ngắn.

Chạy riêng `đóng_mở_một_trăm_lần_không_sót_phiên_và_bộ_theo_dõi` với `--ignored --exact` trên cùng binary mất 247,87 giây. Cả 100 ID khác nhau, mỗi vòng đều hết phiên và ngừng theo dõi sau khi dừng và đóng.

## Cổng M2.5

Chỉ bắt đầu triển khai khi M2 có ít nhất 24 câu đúng trong 30 câu và mọi trích dẫn đều hợp lệ. Lịch bắt đầu giao diện sau M2 giữ nguyên (ADR-0010).

1. Dùng ít nhất hai client MCP độc lập. Mỗi client phải gọi được `flow_search`, `flow_context` và `flow_status`. Thử cả phân trang và trường hợp ngắt mạng với client chạy tại máy.
2. Mở hai repo thử có dữ liệu phân biệt. Kiểm tra từng tiến trình chỉ thấy repo được cấp, từ chối đổi repo hoặc chương trình thực thi và thoát khi đóng đầu vào.
3. Đặt dữ liệu giả dễ nhận biết trong mã, luật, ghi nhớ và kế hoạch. Đối chiếu cả ba [mức quyền](../architecture/security.md), kể cả sau khi thu hồi quyền. Kiểm tra kết quả, bản văn bản, lỗi, cảnh báo và log. Phần bị lược bỏ phải được báo mà không để lộ nội dung.

Ghi lại tên và phiên bản client cùng kết quả từng phép thử. Hỏi model qua MCP và bàn giao phiên nằm ngoài cổng này.

### Kết quả M2.5 ngày 26/12/2026

Đạt trên macOS arm64 tại máy phát triển. Hai client thử độc lập dùng SDK Python 1.30.0 với Python 3.12.16 và SDK TypeScript 1.32.3 với Node 24.24.0. Mỗi client khởi chạy binary debug qua stdio. Cả hai và các tiến trình con chạy trong sandbox macOS cấm mạng. Nguồn luật là chương trình thử bên ngoài hai repo tạm. Không kết nối dịch vụ của nhà cung cấp model.

| Phép thử | Python | TypeScript |
|---|---|---|
| Bắt tay, liệt kê và gọi cả ba công cụ khi chặn mạng | Đạt | Đạt |
| Hai trang, mỗi trang một tệp, đủ hai tệp khác nhau | Đạt | Đạt |
| Hai repo đồng thời có cùng từ khoá và dấu riêng, từ chối đổi repo, chương trình, model và quyền | Đạt | Đạt |
| Local Only, tiêu chuẩn, mở rộng, kiểm cả bản chữ và cấu trúc, không lộ token giả hoặc dữ liệu ngoài quyền | Đạt | Đạt |
| Thu hồi khi đang chạy, chặn trang sau và ngữ cảnh, đóng client không có log lỗi | Đạt | Đạt |

Đã thử huỷ cấp quyền qua terminal và dùng sai khoá local. Client Python bị từ chối ở cả hai trường hợp. Thu hồi repo thứ nhất không ảnh hưởng tới client TypeScript ở repo thứ hai. Test tiến trình kiểm thêm việc đóng stdin, nguồn luật lỗi, con trỏ cũ, số mục bị loại, trường hợp đổi từ tiêu chuẩn sang local và bỏ repo lồng. Đây là phép đo giao thức bằng hai SDK, chưa đo trong ứng dụng agent thương mại.

### Kiểm trên hai worktree, 26/12/2026

Chạy binary debug từ `874f8fa` trên macOS với thư mục nhà tạm, chặn mạng bằng `sandbox-exec`. Hai cây Git cùng gốc, mỗi cây có hai tệp chưa commit cùng khai báo `needle` nhưng thân hàm mang dấu riêng. Client khởi chạy `flow-desk --flow-mcp` với gốc và đường dẫn cây tương ứng.

| Client | Kết nối và gọi công cụ | Tiếp tục phiên |
|---|---|---|
| Python MCP 1.30.0, TypeScript SDK 1.32.3 | Mỗi SDK trên một cây, đủ ba công cụ | Không đo |
| Codex CLI 0.173.0 qua app-server | Đủ ba công cụ trên cả hai cây | Đã gọi sau khi tiếp tục đúng ID của từng luồng có một tin nhắn giả lập |
| Claude Code 2.1.358 | `claude mcp list` báo Connected ở cả hai cây | Chưa xác minh gọi công cụ hay tiếp tục phiên thật khi chặn mạng |

Hai SDK và Codex đọc hai trang khác nhau, nội dung tìm được đúng cây. Bản chữ khớp dữ liệu có cấu trúc. Khi đổi từ extended xuống standard, ngữ cảnh vẫn dùng được nhưng mất mục memory. Sau thu hồi, đọc ngữ cảnh và dùng lại con trỏ đều trả lỗi. Codex cần lịch sử để tiếp tục, luồng trống báo không tìm thấy bản ghi. Bài thử dùng `thread/inject_items` trong thư mục tạm, huỷ đăng ký rồi gọi `thread/resume` và `mcpServer/tool/call`. Không chạy suy luận trên mây.

Đo riêng hai SDK với `flow-local mcp` trên hai repo độc lập đã qua cả ba mức quyền, gồm từ chối sai khoá Local Only. Kết quả này không mở quyền Local Only cho cây phụ của Desk. Các ca [chuyển cấu hình và tiếp tục phiên](../../desk/tests/mcp_servers.rs) dùng agent giả để kiểm đối số và bảo toàn server khác.

### Gọi công cụ và tiếp tục phiên MCP trên hai worktree, 27/12/2026

Đo lại trên macOS với binary debug của `f0be9ca`. Cấp quyền ở repo gốc trong thư mục tạm và bật áp dụng cho các worktree của Desk. Kiểm tra hai worktree cùng gốc. Mỗi cây có hai tệp chưa commit chứa hàm `needle` với dấu riêng. Mỗi client chạy `flow-desk --flow-mcp` với đường dẫn gốc và cây. Nguồn luật là dữ liệu thử. Không dùng tài khoản hoặc mã dự án thật.

| Client | Kết quả | Cách tiếp tục |
|---|---|---|
| Python MCP 1.30.0 và TypeScript SDK 1.32.3 | Mỗi SDK một cây, đủ ba công cụ và hai trang | Ngắt rồi kết nối lại cùng cây |
| Codex CLI 0.180.0 | Cả hai cây, đủ ba công cụ và hai trang | Qua app-server, thêm một tin nhắn thử, huỷ đăng ký rồi tiếp tục đúng ID và gọi lại công cụ |
| Claude Code 2.1.358 | Cả hai cây, đủ ba công cụ và hai trang | Chạy lại CLI với `--resume`, đối chiếu ID và kết quả công cụ được gửi về máy chủ thử |

Cả bốn client đọc đúng cây. Hai trang có đường dẫn khác nhau. Khi hạ từ extended xuống standard, `flow_context` vẫn trả dữ liệu và không còn mục memory. Khi thay cây bằng thư mục thường tại cùng đường dẫn, `flow_search` báo lỗi. Sau thu hồi, cả đọc ngữ cảnh và dùng lại con trỏ cũ đều bị từ chối.

Sandbox chặn mạng của hai SDK và Codex. Riêng Claude chỉ được kết nối tới một cổng loopback, nơi máy chủ giả lập trả các yêu cầu gọi công cụ định trước. Đây là phép thử CLI và giao thức MCP. Chưa đo khả năng model tự chọn công cụ, suy luận trên mây hay thao tác mở tab trong Desk.

## M3 — Tìm mã tiếng Anh từ câu tiếng Việt

Ngày 26/12/2026, đo lớp 1 theo [ADR-0021](../decisions/ADR-0021-vietnamese-search.md) trên macOS arm64, CLI release, không chạy model. **Cả hai bộ dưới đây là dữ liệu phát triển đã lộ. Chưa đo cổng M3.** So cùng câu hỏi và bản sao repo giữa `ded07cb` và lớp 1. Mỗi câu trúng khi một trong năm **đoạn** đầu có đường dẫn khớp bằng chứng. Hai đoạn cùng tệp vẫn chiếm hai vị trí.

Bộ phát triển 60 câu dùng đường dẫn chính xác của bằng chứng có `primary` bật. Loại 8 câu không có bằng chứng. SHA-256 của tệp câu hỏi kèm đáp án là `867c5f68bec02259c58bac4ef564f81c46d645da2b357b399f5c0cdf3a43c67f`.

| Repo | Tiếng Việt trước | Tiếng Việt lớp 1 | Tiếng Anh trước | Tiếng Anh lớp 1 |
|---|---:|---:|---:|---:|
| devpost | 0/6 | 0/6 | 5/7 | 5/7 |
| rustls | 3/7 | 4/7 | 6/6 | 6/6 |
| tower | 5/6 | 5/6 | 5/7 | 5/7 |
| zod | 0/7 | 3/7 | 3/6 | 5/6 |
| **Tổng** | **8/26** | **12/26** | **19/26** | **21/26** |

Trên `zod`, repo lớn nhất với 840 tệp đã quét, trung vị thời gian toàn lệnh là 152,4 ms trước và 153,3 ms sau. Khởi động thử một lượt mỗi bản rồi chạy xen kẽ từng cặp trên 13 câu, sáu vòng đổi thứ tự, 78 lượt mỗi bản. Trên `devpost`, cả sáu câu tiếng Việt vẫn trượt. Nhiều đoạn trong kịch bản thử và dữ liệu mẫu chứa văn bản tiếng Việt ngoài thư mục bản dịch.

Bộ [ask.json](../../evals/ask.json) dùng biểu thức chính quy `cites` như khi chấm hỏi đáp, bỏ 4 câu thiếu trường này. Chỉ đo tìm tệp, không chấm lời trả lời.

| Repo | Tiếng Việt trước | Tiếng Việt lớp 1 | Tiếng Anh trước | Tiếng Anh lớp 1 |
|---|---:|---:|---:|---:|
| flow | 4/4 | 4/4 | 3/4 | 3/4 |
| harness | 3/4 | 3/4 | 3/5 | 3/5 |
| ureq | 3/4 | 4/4 | 5/5 | 5/5 |
| **Tổng** | **10/12** | **11/12** | **11/14** | **11/14** |

Để đo lại hit@5, đặt `FLOW_EVAL_ROOT` trỏ tới thư mục chứa các repo con theo tên trong bộ câu. Mặc định dùng các phiên bản trong `evals/ask.json`. Khi có bộ phát triển ngoài repo, đặt thêm `FLOW_EVAL_SUITE` trỏ tới tệp JSON chứa danh sách câu và `evidence`. Chạy cùng [test đo](../../tests/search_eval.rs) ở hai bản, chép riêng tệp test vào bản cũ nếu chưa có.

```sh
cargo test --locked --release --test search_eval -- --ignored --nocapture
```

### Lớp 2: model viết lại truy vấn, 2026-12-26

Đo `search --rewrite` với Qwen3.6 35B-A3B UD-IQ4_XS, llama.cpp b13368, Apple M6 32 GB, CLI release, context máy chủ 34.000, `--parallel 1` và `--cache-ram 0`. Hai lớp dùng cùng binary, câu hỏi và bản sao repo như trên, mỗi câu một lượt, chạy tuần tự. **Đây vẫn là hai bộ phát triển đã lộ, chưa phải cổng M3.** Tìm mặc định, MCP và `ask` không dùng lớp này.

Bộ phát triển 60 câu, tính 52 câu có bằng chứng:

| Repo | Tiếng Việt lớp 1 | Tiếng Việt lớp 1 + 2 | Tiếng Anh lớp 1 | Tiếng Anh lớp 1 + 2 |
|---|---:|---:|---:|---:|
| devpost | 0/6 | 1/6 | 5/7 | 6/7 |
| rustls | 4/7 | 5/7 | 6/6 | 6/6 |
| tower | 5/6 | 5/6 | 5/7 | 5/7 |
| zod | 3/7 | 4/7 | 5/6 | 5/6 |
| **Tổng** | **12/26** | **15/26** | **21/26** | **22/26** |

Bộ `evals/ask.json`, tính 26 câu có `cites`:

| Repo | Tiếng Việt lớp 1 | Tiếng Việt lớp 1 + 2 | Tiếng Anh lớp 1 | Tiếng Anh lớp 1 + 2 |
|---|---:|---:|---:|---:|
| flow | 4/4 | 4/4 | 3/4 | 3/4 |
| harness | 3/4 | 3/4 | 3/5 | 3/5 |
| ureq | 4/4 | 4/4 | 5/5 | 5/5 |
| **Tổng** | **11/12** | **11/12** | **11/14** | **11/14** |

Thời gian toàn lệnh mỗi truy vấn, gồm quét repo và gọi model:

| Bộ | Lớp 1: trung vị, p95 | Lớp 1 + 2: trung vị, p95 |
|---|---|---|
| 60 câu | 60 ms, 154 ms | 1,30 giây, 1,46 giây |
| `evals/ask.json` | 27 ms, 47 ms | 1,14 giây, 1,26 giây |

Để đo lớp 2, chạy `llama-server` ở `127.0.0.1:8080` rồi thêm `FLOW_EVAL_REWRITE=1` vào lệnh đo ở trên.

### Kết quả cổng M3, 2026-12-26: chưa đạt

Bộ cổng có 20 câu, 10 câu tiếng Việt và 10 câu tiếng Anh, trên reqwest 0.13.5, @reduxjs/toolkit 2.17.0, openpyxl 3.1.5 và ratatui 0.29.0. Chưa repo nào trong số này được dùng để tinh chỉnh. Hai phiên agent soạn câu độc lập, mỗi phiên 10 câu, không chạy công cụ tìm kiếm của FLOW trên câu của mình. Người tinh chỉnh hai lớp không được đọc bộ này. Bộ được khoá lúc 13:26 trước khi chấm. SHA-256 của tệp câu hỏi là `856bbfc844893fec0ebfd6ce7e47f86485e92035cced9072568b48336ad26ac0`, của cây mã bốn repo là `4daaa0462ddc381f771e4c9778ca95d405c060d0db982cb8271a544d20fe96ce`. Khoá được kiểm lại ngay trước khi chấm.

Chấm một lượt, tuần tự, trên cùng máy và cùng cấu hình `llama-server` như lớp 2. Bản trước M3 là `ded07cb`, binary `43ef1aa3…f9d8ab`. Bản có hai lớp là `b6b998c`, binary `f9123cf0…c77248`. Một câu trúng khi tệp bằng chứng chính nằm trong năm đoạn đầu.

| Bản | Tổng | Tiếng Việt | Tiếng Anh | reqwest | redux-toolkit | openpyxl | ratatui | Thời gian trung vị, lâu nhất |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| Trước M3 | 9/20 | 3/10 | 6/10 | 4/5 | 2/5 | 2/5 | 1/5 | 0,03 giây, 0,43 giây |
| Lớp 1 | 11/20 | 5/10 | 6/10 | 5/5 | 3/5 | 3/5 | 0/5 | 0,03 giây, 0,42 giây |
| Lớp 1 + 2 | **14/20** | 7/10 | 7/10 | 5/5 | 3/5 | 3/5 | 3/5 | 1,61 giây, 2,36 giây |

Ngưỡng cổng là 17/20 nên M3 chưa qua. Hai lớp cùng tăng 5 câu so với trước M3. Lớp 1 làm một câu tiếng Việt ở ratatui trượt, lớp 2 lấy lại câu đó. Theo quy tắc của lộ trình, dừng lại để chọn hướng khác trước khi đi tiếp. Bộ 20 câu đã dùng một lần để chấm nên lần chấm cổng sau cần bộ mới soạn theo cùng cách.

### Hướng 3: cắt đoạn theo khai báo, 2026-12-26

Sau lượt chấm cổng, người dùng chốt thử cắt đoạn theo khai báo và cộng điểm tên định danh theo [ADR-0023](../decisions/ADR-0023-declaration-chunks.md). So `84793d7` với bản có cách cắt mới, cùng máy, model và cấu hình `llama-server` như lớp 2, mỗi câu lấy năm đoạn đầu. **Cả ba bộ dưới đây là dữ liệu phát triển đã lộ, dùng để chọn tham số, không phải kết quả cổng M3.** Bộ 20 câu là bộ cổng cũ đã dùng một lần.

| Bộ | Repo | Ngôn ngữ | Mặc định trước | Mặc định sau | `--rewrite` trước | `--rewrite` sau |
|---|---|---|---:|---:|---:|---:|
| 60 câu | devpost | vi | 0/6 | 0/6 | 1/6 | 1/6 |
| 60 câu | devpost | en | 5/7 | 6/7 | 6/7 | 5/7 |
| 60 câu | rustls | vi | 4/7 | 4/7 | 5/7 | 5/7 |
| 60 câu | rustls | en | 6/6 | 6/6 | 6/6 | 5/6 |
| 60 câu | tower | vi | 5/6 | 5/6 | 5/6 | 5/6 |
| 60 câu | tower | en | 5/7 | 5/7 | 5/7 | 5/7 |
| 60 câu | zod | vi | 3/7 | 4/7 | 4/7 | 4/7 |
| 60 câu | zod | en | 5/6 | 6/6 | 5/6 | 5/6 |
| 20 câu | openpyxl | vi | 1/3 | 1/3 | 1/3 | 2/3 |
| 20 câu | openpyxl | en | 2/2 | 2/2 | 2/2 | 2/2 |
| 20 câu | ratatui | vi | 0/2 | 1/2 | 2/2 | 1/2 |
| 20 câu | ratatui | en | 0/3 | 2/3 | 1/3 | 2/3 |
| 20 câu | redux-toolkit | vi | 1/2 | 1/2 | 1/2 | 1/2 |
| 20 câu | redux-toolkit | en | 2/3 | 2/3 | 2/3 | 2/3 |
| 20 câu | reqwest | vi | 3/3 | 3/3 | 3/3 | 3/3 |
| 20 câu | reqwest | en | 2/2 | 2/2 | 2/2 | 2/2 |
| `ask.json` | flow | vi | 4/4 | 3/4 | 4/4 | 3/4 |
| `ask.json` | flow | en | 3/4 | 3/4 | 3/4 | 3/4 |
| `ask.json` | harness | vi | 3/4 | 3/4 | 3/4 | 3/4 |
| `ask.json` | harness | en | 3/5 | 3/5 | 3/5 | 4/5 |
| `ask.json` | ureq | vi | 4/4 | 4/4 | 4/4 | 4/4 |
| `ask.json` | ureq | en | 5/5 | 5/5 | 5/5 | 5/5 |

| Tổng | Mặc định trước | Mặc định sau | `--rewrite` trước | `--rewrite` sau |
|---|---:|---:|---:|---:|
| 60 câu (52 câu có bằng chứng) | 33/52 | 36/52 | 37/52 | 35/52 |
| 20 câu | 11/20 | 14/20 | 14/20 | 15/20 |
| `ask.json` (26 câu có `cites`) | 22/26 | 21/26 | 22/26 | 22/26 |
| Tiếng Việt | 28/48 | 29/48 | 33/48 | 32/48 |
| Tiếng Anh | 38/50 | 42/50 | 40/50 | 40/50 |
| **Cả ba bộ** | **66/98** | **71/98** | **73/98** | **72/98** |

Tìm mặc định tăng 5 câu, gần hết ở tiếng Anh. `--rewrite` giảm 1 câu, nên hướng này không cải thiện chế độ đạt điểm cao nhất ở lượt chấm cổng. Trên bộ 20 câu, cả hai chế độ vẫn dưới 17/20. Riêng cách cắt mới, chưa cộng điểm tên, đạt 69/98 và 70/98; cộng điểm tên thêm 2 câu ở mỗi chế độ. Các mức cộng 3, 6, 10 và 20, thử khi còn tính cả tên lớp chứa phương thức, chỉ lệch nhau tối đa 3 câu khi tìm mặc định, 1 câu với `--rewrite`, nên chênh lệch nhỏ chưa đủ để kết luận. Mức 10 và việc chỉ dùng tên của chính khai báo được chọn trên ba bộ này.

Thời gian toàn lệnh, chạy xen kẽ hai bản trên cùng câu hỏi trong lúc máy còn việc biên dịch khác. Tìm mặc định lấy lượt nhanh nhất trong ba lượt của mỗi câu. `--rewrite` đo một lượt trên bộ 20 câu.

| Bộ | Trước: trung vị, p95 | Sau: trung vị, p95 |
|---|---|---|
| 60 câu, mặc định | 58,9 ms, 154,9 ms | 62,0 ms, 169,6 ms |
| 20 câu, mặc định | 29,2 ms, 64,8 ms | 32,4 ms, 66,5 ms |
| `ask.json`, mặc định | 26,8 ms, 43,7 ms | 27,9 ms, 44,7 ms |
| 20 câu, `--rewrite` | 1,25 giây, 1,58 giây | 1,22 giây, 1,40 giây |

### Hướng 4: embedding, 2026-12-26

Thử `search --semantic` kết hợp BM25 với embedding chạy tại máy, ở nhánh của [PR #96](https://github.com/baodhg/FLOW/pull/96). Ngày 26/12/2026, người dùng chốt để PR ở dạng draft, không merge: mức tăng nằm trong vùng nhiễu của bộ đã dùng để chọn tham số, lần tìm đầu chậm và cache lớn. Tìm kiếm trên main không có chế độ này. Đo với EmbeddingGemma 2 Q8_0 trên `llama-server --embedding` cấu hình mặc định, llama.cpp b13368, Apple M6 32 GB, CLI release. `--rewrite` dùng model và cấu hình của lớp 2. Bốn chế độ dùng cùng binary, mỗi câu một lượt, lấy năm đoạn đầu. **Cả ba bộ đều là dữ liệu phát triển đã lộ, dùng để chọn tham số, không phải kết quả cổng M3.** Tìm mặc định, MCP, `context` và `ask` không đổi.

| Bộ | Repo | Ngôn ngữ | Mặc định | `--rewrite` | `--semantic` | `--semantic --rewrite` |
|---|---|---|---:|---:|---:|---:|
| 60 câu | devpost | en | 6/7 | 5/7 | 6/7 | 6/7 |
| 60 câu | devpost | vi | 0/6 | 1/6 | 1/6 | 2/6 |
| 60 câu | rustls | en | 6/6 | 5/6 | 6/6 | 6/6 |
| 60 câu | rustls | vi | 4/7 | 5/7 | 6/7 | 6/7 |
| 60 câu | tower | en | 5/7 | 5/7 | 6/7 | 6/7 |
| 60 câu | tower | vi | 5/6 | 5/6 | 5/6 | 4/6 |
| 60 câu | zod | en | 6/6 | 5/6 | 6/6 | 6/6 |
| 60 câu | zod | vi | 4/7 | 4/7 | 3/7 | 2/7 |
| 20 câu | openpyxl | en | 2/2 | 2/2 | 2/2 | 2/2 |
| 20 câu | openpyxl | vi | 1/3 | 2/3 | 1/3 | 2/3 |
| 20 câu | ratatui | en | 2/3 | 2/3 | 2/3 | 2/3 |
| 20 câu | ratatui | vi | 1/2 | 1/2 | 1/2 | 1/2 |
| 20 câu | redux-toolkit | en | 2/3 | 2/3 | 2/3 | 2/3 |
| 20 câu | redux-toolkit | vi | 1/2 | 1/2 | 1/2 | 1/2 |
| 20 câu | reqwest | en | 2/2 | 2/2 | 2/2 | 2/2 |
| 20 câu | reqwest | vi | 3/3 | 3/3 | 3/3 | 3/3 |
| `ask.json` | flow | en | 3/4 | 3/4 | 3/4 | 3/4 |
| `ask.json` | flow | vi | 3/4 | 3/4 | 3/4 | 3/4 |
| `ask.json` | harness | en | 3/5 | 4/5 | 4/5 | 4/5 |
| `ask.json` | harness | vi | 3/4 | 3/4 | 3/4 | 4/4 |
| `ask.json` | ureq | en | 5/5 | 5/5 | 5/5 | 5/5 |
| `ask.json` | ureq | vi | 4/4 | 4/4 | 4/4 | 3/4 |

| Tổng | Mặc định | `--rewrite` | `--semantic` | `--semantic --rewrite` |
|---|---:|---:|---:|---:|
| 60 câu (52 câu có bằng chứng) | 36/52 | 35/52 | 39/52 | 38/52 |
| 20 câu | 14/20 | 15/20 | 14/20 | 15/20 |
| `ask.json` (26 câu có `cites`) | 21/26 | 22/26 | 22/26 | 22/26 |
| Tiếng Việt | 29/48 | 32/48 | 31/48 | 31/48 |
| Tiếng Anh | 42/50 | 40/50 | 44/50 | 44/50 |
| **Cả ba bộ** | **71/98** | **72/98** | **75/98** | **75/98** |

`--semantic` tăng 4 câu so với mặc định và 3 câu so với `--rewrite`. Mức tăng nhỏ, tham số lại được chọn trên chính các câu này, nên chưa đủ để kết luận có cải thiện trên câu mới. Trên bộ 20 câu, không chế độ nào vượt 15/20, vẫn dưới ngưỡng 17/20. Các câu tiếng Việt trên `zod` giảm từ 4/7 xuống 3/7, và còn 2/7 khi dùng cả hai cờ.

Các cách kết hợp đã thử, tính lại ngoài CLI từ điểm BM25 và cosine đã ghi của từng đoạn:

- Chỉ dùng embedding, đã nhân trọng số tệp: 72/98.
- Phần `title` của đoạn: `none` hoặc đường dẫn tệp. Trên bộ 60 câu, đường dẫn đạt 35 đến 39 câu, `none` đạt 33 đến 37 câu, trên cùng 16 cặp hệ số. Chọn đường dẫn.
- Cộng nghịch đảo thứ hạng, hệ số 0, 3, 5, 7, 10, 15, 20, 40, 60 và trọng số embedding 0,5, 0,75, 1, 1,25, 1,5, 2, 3: 70 đến 78 câu khi không viết lại, 72 đến 77 câu khi có. Chọn hệ số 3 và hai trọng số bằng nhau, nằm giữa vùng 75 đến 76 câu, thay vì điểm cao nhất ở hệ số 0. Phép tính ngoài cho cặp này là 76 và 75 câu, CLI đo được 75 và 75; chưa tìm nguyên nhân lệch một câu.
- Tổng có trọng số của điểm BM25 và cosine đã chuẩn hoá, trọng số 0,5, 1, 2, 3, 5: 70 đến 73 câu và 73 đến 76 câu.

Thời gian toàn lệnh khi cache đã có, chạy xen kẽ hai chế độ, lấy lượt nhanh nhất trong ba lượt mỗi câu. Máy có việc biên dịch khác chạy cùng lúc:

| Bộ | Mặc định: trung vị, p95 | `--semantic`: trung vị, p95 |
|---|---|---|
| 60 câu | 70,4 ms, 189,9 ms | 98,9 ms, 253,3 ms |
| 20 câu | 36,8 ms, 75,0 ms | 61,4 ms, 107,3 ms |
| `ask.json` | 32,3 ms, 53,4 ms | 55,8 ms, 80,1 ms |

Trên bộ 20 câu, mỗi câu một lượt, `--rewrite` mất 1,52 giây, p95 1,66 giây; thêm `--semantic` là 1,44 giây, p95 1,64 giây. Chênh lệch này nằm trong mức nhiễu của lần đo.

Lần tìm đầu, khi cache trống, đo một lượt trên mỗi repo trong 11 repo: trung vị 37,2 giây, p95 và lâu nhất 294,8 giây. Repo lâu nhất là `zod`: 840 tệp, 13.915 vector, tệp cache 43.192.172 byte. Repo nhanh nhất là `tower`: 1.075 vector trong 11,0 giây, 3.336.812 byte. Các lượt này cũng chịu ảnh hưởng của việc khác trên máy.

Để đo lại, chạy `llama-server -m <model> --embedding --host 127.0.0.1 --port 8081`, thêm `FLOW_EVAL_SEMANTIC=1` và `FLOW_EVAL_HOME` trỏ tới một thư mục tạm để cache không vào thư mục nhà. Có thể dùng cùng `FLOW_EVAL_REWRITE=1`.

### Đối chứng xếp hạng sau ADR-0023, 26/12/2026

Trên bản `874f8fa`, chạy lại ba bộ phát triển ở trên bằng CLI release mặc định, năm đoạn đầu. Giữ nguyên cách cắt, từng lượt chỉ thay yếu tố đang thử. Cả bản gốc và năm biến thể đều trúng **36/52, 14/20 và 21/26**. Đối chiếu từng câu không có câu nào đổi từ trúng sang trượt hoặc ngược lại.

- Tăng trọng số đường dẫn từ 3 lên 6 hoặc tên khai báo từ 10 lên 20, mỗi lần một yếu tố.
- Sau khi chọn đoạn không chồng lấn, nhân điểm đoạn thứ hai cùng tệp với 0,5 hoặc nhân điểm bản sao nguyên văn sau lần xuất hiện đầu với 0,25. Thử cả hai riêng và kết hợp rồi xếp lại theo điểm giảm dần, giữ thứ tự khi bằng điểm.

Đối chứng dương dùng năm tệp Rust giống nhau chứa `fn renew_session() { refresh(); }` và một tệp chứa `fn store() { if expired() { renew_session(); } }`. Với truy vấn `renew session`, giảm điểm bản sao đưa tệp thứ sáu lên hạng hai. Chưa có lợi ích trên 98 câu thực tế nên giữ cách tính cũ. Phép thử này chưa đo đoạn chỉ giống một phần, độ đúng câu trả lời hoặc chế độ viết lại truy vấn.

### Chấm kín sau ADR-0023, 26/12/2026

**Đạt 17/20 với `--rewrite`, đúng ngưỡng đã duyệt. Mặc định đạt 16/20.** Hai phiên độc lập soạn mỗi phiên 10 câu, mỗi repo 5 câu. Khoá đề và cây mã trước thử nghiệm xếp hạng. Chọn trước `--rewrite` làm kết quả chính và khoá binary cùng cấu hình trước khi chấm. Mỗi chế độ chạy một lượt tuần tự, tính trúng theo đường dẫn bằng chứng chính trong năm đoạn đầu. Không dùng lại đề này cho lần kiểm kín sau.

| Repo | Mặc định Việt | Mặc định Anh | Viết lại Việt | Viết lại Anh |
|---|---:|---:|---:|---:|
| indexmap 2.15.0 | 1/2 | 2/3 | 2/2 | 2/3 |
| regex 1.13.2 | 1/2 | 3/3 | 1/2 | 3/3 |
| serde_json 1.0.157 | 3/3 | 2/2 | 3/3 | 2/2 |
| syn 2.0.119 | 2/3 | 2/2 | 2/3 | 2/2 |
| **Tổng** | **7/10** | **9/10** | **8/10** | **9/10** |

Trên macOS arm64, CLI release `874f8fa`, Qwen3.6 35B-A3B UD-IQ4_XS, context 34.000, một luồng yêu cầu, `--cache-ram 0`. Trung vị và p95 toàn lệnh lần lượt là 65,8 và 203,2 ms ở mặc định, 3,16 và 4,33 giây khi viết lại. Máy có tải khác. Cả bốn gói lấy từ cache Cargo đều là Rust. Không suy rộng sang ngôn ngữ khác hay quy toàn bộ chênh lệch so với bộ cũ cho thuật toán.

Trước khi chạy [phép chấm](../../tests/search_eval.rs), kiểm lại SHA-256, số câu, ngôn ngữ và tệp bằng chứng. Đối chứng âm từ chối bộ cũ và từng nửa đề riêng. Băm cây theo thứ tự tên gói rồi đường dẫn, mỗi tệp góp đường dẫn tương đối gồm tên gói, byte 0 và SHA-256 nhị phân của nội dung.

| Thành phần | SHA-256 |
|---|---|
| Đề | `7b8b9cc3212961f33077fc4dd68d46d85b338d794df22f313387c08f0cf6e9b2` |
| Bốn cây mã | `b5c60fd70f7ce055a8540bb5bc52597bfe3d0f134d8e31aa892ed9fcba773a54` |
| CLI | `9132ea7a369c5591c2e170d68470bd0d25a245b8ea7e0082f449a5fcc6a7cf1f` |
| Chương trình chấm | `6176d247adaf2b68dea8faa4180c8afe29371879eef4cd7bbabd5445cb9a75a6` |

### Chấm kín bộ thứ hai sau ADR-0023, 26/12/2026

**Chưa đạt: 15/20 với `--rewrite`, dưới ngưỡng 17/20. Mặc định đạt 10/20.** Người dùng chốt chấm thêm bộ này để kiểm lại kết quả 17/20 ở trên trước khi công nhận M3. Bộ gồm 20 câu, 10 câu tiếng Việt và 10 câu tiếng Anh, trên lettre 0.11.26 (Rust), @trpc/server 11.37.2 (TypeScript), beets 2.15.0 (Python) và image 0.25.10 (Rust). Hai phiên agent soạn độc lập, mỗi phiên 10 câu, không chạy công cụ tìm kiếm của FLOW. Bộ được khoá lúc 14:07, trước khi các phiên tinh chỉnh tìm kiếm chạy xong, và chưa phiên nào được đọc.

Trước khi chấm đã kiểm lại SHA-256 của đề và cây mã, rồi ghi lúc 16:05 chế độ chính là `--rewrite`, bản `874f8fa`, binary `4bea26d0…51b4f9` và ngưỡng 17/20. Binary dựng lại khác mã băm với lần chấm ở trên vì đường dẫn dựng khác nhau. Cấu hình `llama-server` giống lần chấm ở trên. Mỗi chế độ chạy một lượt tuần tự, một câu trúng khi tệp bằng chứng chính nằm trong năm đoạn đầu.

| Repo | Mặc định Việt | Mặc định Anh | Viết lại Việt | Viết lại Anh |
|---|---:|---:|---:|---:|
| lettre 0.11.26 | 1/3 | 2/2 | 2/3 | 2/2 |
| @trpc/server 11.37.2 | 2/2 | 1/3 | 2/2 | 2/3 |
| beets 2.15.0 | 1/3 | 0/2 | 3/3 | 0/2 |
| image 0.25.10 | 0/2 | 3/3 | 1/2 | 3/3 |
| **Tổng** | **4/10** | **6/10** | **8/10** | **7/10** |

Thời gian trung vị và lâu nhất: 0,04 và 0,45 giây ở mặc định, 1,22 và 1,47 giây khi viết lại.

| Thành phần | SHA-256 |
|---|---|
| Đề | `94350a6141017d573e4ce0096d7b709858c36b7c3740397c11d4f31fc321ce13` |
| Bốn cây mã | `349e4c6bb9e1e6c1bdb4a5fa4041e4c1bb8969fe304d6b989044fb047f7ae43d` |
| CLI | `4bea26d05ef13abec7bcb1b7fb8af53c9c8b8a03ca8dd57bd04fe021d251b4f9` |

Cộng ba lượt chấm kín với chế độ viết lại: 14/20 ở `b6b998c`, rồi 17/20 và 15/20 ở `874f8fa`. Câu tiếng Việt khi viết lại đạt 8/10 ở cả hai bộ sau, phần còn trượt chủ yếu ở câu tiếng Anh và ở beets. Bộ này đã dùng một lần nên không dùng lại cho lần chấm kín sau. Sau lượt này, người dùng chốt [cách đo mới](#cách-đo-cổng-m3-tối-đa-3-lần-tìm-26122026).

### Cách đo cổng M3: tối đa 3 lần tìm, 26/12/2026

Ngày 2026-12-26, người dùng chốt đổi cách đo cổng M3 cho khớp cách agent dùng tìm kiếm và giữ ngưỡng 17/20. Lý do: ba lượt chấm kín với một lần tìm đạt 14, 17 và 15/20, trong khi agent thật tìm nhiều lần, xem kết quả rồi đổi truy vấn.

> Mỗi câu, model tại máy được tìm tối đa 3 lần. Lần 1 là câu hỏi gốc. Các lần sau model tự viết truy vấn sau khi xem kết quả lần trước. Một câu trúng nếu tệp bằng chứng chính nằm trong năm đoạn đầu của bất kỳ lần tìm nào.

**Cổng M3: hit@5 qua tối đa 3 lần tìm do model tại máy tự viết truy vấn, ít nhất 17/20 trên bộ câu kín chưa dùng.** Lần chấm theo cách này dùng bộ kín thứ ba được soạn riêng. Các số đo một lần tìm ở trên giữ nguyên và không so thẳng với số đo theo cách mới.

[Phép chấm](../../tests/search_eval.rs) làm như sau:

- Cả ba lần đều chạy `flow-local search --limit 5` ở chế độ mặc định, không có `--rewrite`.
- Sau lần 1 và lần 2, gửi cho `llama-server` ở `127.0.0.1:8080` câu hỏi gốc, các truy vấn đã dùng và năm kết quả của lần vừa rồi, gồm đường dẫn, dòng và tối đa 1.200 ký tự mỗi đoạn. Phần bị cắt được đếm trong `omitted_chars`. Nhiệt độ 0, tắt suy nghĩ, đầu ra theo schema. Model không nhận đáp án hay bằng chứng và không biết câu đã trúng hay chưa.
- Model trả `done` để dừng hoặc `query` cho lần kế tiếp, tối đa 200 ký tự và không có ký tự điều khiển. Các trường khác bị bỏ qua. Sau lần 3 không hỏi model nữa.
- Model lỗi, trả sai định dạng hoặc truy vấn khiến lệnh tìm lỗi thì câu đó tính trượt kèm lý do, kể cả khi lần tìm trước đã trúng.

Chạy `llama-server` theo cấu hình lớp 2 rồi đặt `FLOW_EVAL_MULTI_SEARCH=1`, không dùng cùng `FLOW_EVAL_REWRITE=1`:

```sh
FLOW_EVAL_MULTI_SEARCH=1 cargo test --locked --release --test search_eval -- --ignored --nocapture
```

Có thể thêm `FLOW_EVAL_RANK=1` khi phân tích bộ phát triển. Sau khi chấm xong, mỗi câu có bằng chứng được tìm lại đúng một lần bằng câu gốc với `--limit 10`. MRR@10 là trung bình nghịch đảo hạng đoạn đầu đúng tệp theo cùng tiêu chí trên, trượt tính 0. Mười đoạn này không đưa cho model và thời gian đo riêng. Không bật cùng chế độ viết lại.

Hai chỉ số bổ sung dùng các lượt tìm năm đoạn ban đầu. Một câu đủ dòng khi mỗi khoảng dòng chính nằm trọn trong một đoạn đúng tệp. Chỉ tính câu có đủ khoảng dòng chính. Một câu nhiều tệp đạt khi hợp các lượt có đủ mọi đường dẫn chính khác nhau, chỉ tính câu có ít nhất hai đường dẫn chính. Lỗi model tính trượt. Số câu bị loại khỏi từng chỉ số được ghi riêng trong nhóm có bằng chứng, mẫu số bằng 0 hiện `N/A`.

#### Số đo trên bộ phát triển

**Bốn bộ dưới đây đều đã lộ hoặc đã dùng để chấm, nên đây là số đo phát triển, không phải kết quả cổng M3.** Đo ngày 26/12/2026 với Qwen3.6 35B-A3B UD-IQ4_XS, llama.cpp b13368, Apple M6 32 GB, CLI release, context 34.000, `--parallel 1`, `--cache-ram 0`, `--reasoning-budget 256` và `--reasoning-format deepseek`. Mỗi câu một lượt, chạy tuần tự. Dùng một phiên bản prompt duy nhất, không chỉnh sau khi xem kết quả. Không câu nào gặp lỗi model.

| Bộ | Một lần tìm | Tối đa 3 lần | Tiếng Việt, một lần → tối đa 3 lần | Tiếng Anh, một lần → tối đa 3 lần | Trúng lần đầu ở lần 1 / 2 / 3 | Số lần tìm | Một lần tìm: trung vị, p95 | Tối đa 3 lần: trung vị, p95 |
|---|---:|---:|---:|---:|---:|---:|---|---|
| 60 câu (52 câu có bằng chứng) | 36/52 | 47/52 | 13/26 → 22/26 | 23/26 → 25/26 | 36 / 11 / 0 | 126 | 63 ms, 205 ms | 3,85 giây, 4,91 giây |
| 20 câu, bộ cổng đầu | 14/20 | 18/20 | 6/10 → 9/10 | 8/10 → 9/10 | 14 / 2 / 2 | 48 | 34 ms, 76 ms | 3,28 giây, 4,30 giây |
| 20 câu, bộ kín thứ hai | 10/20 | 19/20 | 4/10 → 10/10 | 6/10 → 9/10 | 10 / 7 / 2 | 53 | 41 ms, 124 ms | 3,79 giây, 4,50 giây |
| `ask.json` (26 câu có `cites`) | 21/26 | 25/26 | 10/12 → 12/12 | 11/14 → 13/14 | 21 / 3 / 1 | 52 | 27 ms, 47 ms | 3,23 giây, 5,23 giây |
| **Cả bốn bộ** | **81/118** | **109/118** | **33/58 → 53/58** | **48/60 → 56/60** | **81 / 23 / 5** | **279** | | |

Theo repo, thời gian là của cả câu với tối đa 3 lần tìm:

| Bộ | Repo | Ngôn ngữ | Một lần tìm | Tối đa 3 lần | Trúng lần đầu ở lần 1 / 2 / 3 | Số lần tìm | Trung vị, p95 |
|---|---|---|---:|---:|---:|---:|---|
| 60 câu | devpost | en | 6/7 | 6/7 | 6 / 0 / 0 | 17 | 4,21 giây, 4,91 giây |
| 60 câu | devpost | vi | 0/6 | 5/6 | 0 / 5 / 0 | 17 | 4,75 giây, 4,93 giây |
| 60 câu | rustls | en | 6/6 | 6/6 | 6 / 0 / 0 | 11 | 2,22 giây, 3,97 giây |
| 60 câu | rustls | vi | 4/7 | 6/7 | 4 / 2 / 0 | 17 | 3,70 giây, 4,75 giây |
| 60 câu | tower | en | 5/7 | 7/7 | 5 / 2 / 0 | 16 | 3,26 giây, 4,06 giây |
| 60 câu | tower | vi | 5/6 | 6/6 | 5 / 1 / 0 | 16 | 3,42 giây, 4,14 giây |
| 60 câu | zod | en | 6/6 | 6/6 | 6 / 0 / 0 | 12 | 4,27 giây, 5,84 giây |
| 60 câu | zod | vi | 4/7 | 5/7 | 4 / 1 / 0 | 20 | 3,94 giây, 4,74 giây |
| 20 câu, bộ cổng đầu | openpyxl | en | 2/2 | 2/2 | 2 / 0 / 0 | 4 | 2,59 giây, 3,76 giây |
| 20 câu, bộ cổng đầu | openpyxl | vi | 1/3 | 3/3 | 1 / 1 / 1 | 8 | 2,96 giây, 3,16 giây |
| 20 câu, bộ cổng đầu | ratatui | en | 2/3 | 3/3 | 2 / 1 / 0 | 8 | 4,05 giây, 4,30 giây |
| 20 câu, bộ cổng đầu | ratatui | vi | 1/2 | 2/2 | 1 / 0 / 1 | 6 | 3,50 giây, 3,73 giây |
| 20 câu, bộ cổng đầu | redux-toolkit | en | 2/3 | 2/3 | 2 / 0 / 0 | 7 | 3,65 giây, 3,85 giây |
| 20 câu, bộ cổng đầu | redux-toolkit | vi | 1/2 | 1/2 | 1 / 0 / 0 | 5 | 3,88 giây, 4,49 giây |
| 20 câu, bộ cổng đầu | reqwest | en | 2/2 | 2/2 | 2 / 0 / 0 | 2 | 1,35 giây, 1,56 giây |
| 20 câu, bộ cổng đầu | reqwest | vi | 3/3 | 3/3 | 3 / 0 / 0 | 8 | 2,95 giây, 3,22 giây |
| 20 câu, bộ kín thứ hai | beets | en | 0/2 | 1/2 | 0 / 0 / 1 | 6 | 4,13 giây, 4,40 giây |
| 20 câu, bộ kín thứ hai | beets | vi | 1/3 | 3/3 | 1 / 2 / 0 | 9 | 4,27 giây, 4,67 giây |
| 20 câu, bộ kín thứ hai | image | en | 3/3 | 3/3 | 3 / 0 / 0 | 9 | 3,48 giây, 4,50 giây |
| 20 câu, bộ kín thứ hai | image | vi | 0/2 | 2/2 | 0 / 2 / 0 | 6 | 3,29 giây, 3,32 giây |
| 20 câu, bộ kín thứ hai | lettre | en | 2/2 | 2/2 | 2 / 0 / 0 | 5 | 3,76 giây, 3,77 giây |
| 20 câu, bộ kín thứ hai | lettre | vi | 1/3 | 3/3 | 1 / 1 / 1 | 9 | 3,88 giây, 3,89 giây |
| 20 câu, bộ kín thứ hai | trpc-server | en | 1/3 | 3/3 | 1 / 2 / 0 | 5 | 3,60 giây, 4,11 giây |
| 20 câu, bộ kín thứ hai | trpc-server | vi | 2/2 | 2/2 | 2 / 0 / 0 | 4 | 4,00 giây, 4,19 giây |
| `ask.json` | flow | en | 3/4 | 4/4 | 3 / 1 / 0 | 8 | 3,25 giây, 5,23 giây |
| `ask.json` | flow | vi | 3/4 | 4/4 | 3 / 1 / 0 | 6 | 2,75 giây, 3,86 giây |
| `ask.json` | harness | en | 3/5 | 4/5 | 3 / 1 / 0 | 12 | 4,00 giây, 5,18 giây |
| `ask.json` | harness | vi | 3/4 | 4/4 | 3 / 0 / 1 | 10 | 4,76 giây, 5,23 giây |
| `ask.json` | ureq | en | 5/5 | 5/5 | 5 / 0 / 0 | 7 | 1,92 giây, 2,74 giây |
| `ask.json` | ureq | vi | 4/4 | 4/4 | 4 / 0 / 0 | 9 | 2,87 giây, 3,86 giây |

Tối đa 3 lần tìm cho model xem tới 15 đoạn thay vì 5. Để đối chứng, chạy một lần tìm với câu hỏi gốc nhưng lấy 15 đoạn: đạt 40/52, 16/20, 14/20 và 24/26, tổng 94/118. Vậy trong 28 câu tăng thêm, 13 câu ứng với mức tăng khi chỉ xem nhiều đoạn hơn, 15 câu là phần hơn của việc đổi truy vấn. Phép đối chứng chạy ngoài tệp chấm, cùng binary và cùng cách tính trúng.

Model đôi khi gửi lại đúng truy vấn vừa dùng dù prompt yêu cầu không lặp. Lần tìm lặp vẫn tính vào giới hạn 3 lần. Trong 81 câu trúng ngay lần 1, model vẫn tìm thêm ở 57 câu.

| Thành phần | SHA-256 |
|---|---|
| Tệp chấm `tests/search_eval.rs` | `28d5d3c4a102e649d7d8ca71161847e50f1727497ee2670ba799728f82245ebd` |
| CLI | `4e6a4dc2c9d1f9c764803b7a2623ef9ba97a6e69b9526f3d7ce06b2576f47bea` |
| Bộ 60 câu | `867c5f68bec02259c58bac4ef564f81c46d645da2b357b399f5c0cdf3a43c67f` |
| Bộ cổng đầu | `856bbfc844893fec0ebfd6ce7e47f86485e92035cced9072568b48336ad26ac0` |
| Bộ kín thứ hai | `94350a6141017d573e4ce0096d7b709858c36b7c3740397c11d4f31fc321ce13` |
| `evals/ask.json` | `3f4f71b49c2c64cbce364634ef7b219eedbf2bce04ee1059149d0389e70e554a` |

### Kết quả cổng M3 theo cách đo tối đa 3 lần tìm, 26/12/2026: đạt

**Đạt 17/20, đúng ngưỡng.** Tìm một lần đầu tiên đạt 10/20. Tiếng Việt 10/10, tiếng Anh 7/10.

Bộ kín thứ ba có 20 câu, 10 câu tiếng Việt và 10 câu tiếng Anh, trên quinn-proto 0.11.19 (Rust), @xterm/xterm 6.0.0 (TypeScript), httpie 3.2.4 (Python) và hashicorp/raft 1.8.0 (Go). Chưa repo nào trong số này từng được dùng. Hai phiên agent soạn độc lập, mỗi phiên 10 câu, không chạy công cụ tìm kiếm của FLOW. Bộ được khoá lúc 16:12, trước khi công cụ chấm mới được merge. Phiên viết công cụ chấm không được đọc bộ này.

Lúc 16:28, trước khi chấm, đã ghi lại cách chấm: bản `2074c28`, tệp chấm `tests/search_eval.rs` có SHA-256 phải khớp, cấu hình model, ngưỡng 17/20, chấm một lượt, model lỗi tính trượt. Ngay trước khi chạy, kiểm lại SHA-256 của đề và cây mã. Chạy một lượt lúc 17:01, trên macOS arm64 với Qwen3.6 35B-A3B UD-IQ4_XS, llama.cpp b13368, context 34.048, `--parallel 1`, `--cache-ram 0`. Không có lỗi model.

| Repo | Việt, lần đầu | Việt, tối đa 3 lần | Anh, lần đầu | Anh, tối đa 3 lần |
|---|---:|---:|---:|---:|
| quinn-proto 0.11.19 | 2/2 | 2/2 | 2/3 | 2/3 |
| @xterm/xterm 6.0.0 | 1/3 | 3/3 | 0/2 | 0/2 |
| httpie 3.2.4 | 2/3 | 3/3 | 1/2 | 2/2 |
| hashicorp/raft 1.8.0 | 0/2 | 2/2 | 2/3 | 3/3 |
| **Tổng** | **5/10** | **10/10** | **5/10** | **7/10** |

Câu trúng lần đầu ở lần tìm thứ nhất, thứ hai và thứ ba lần lượt là 10, 5 và 2 câu. Dùng 53 lần tìm cho 20 câu. Mỗi câu mất trung vị 3,75 giây, p95 4,46 giây. Lần tìm đầu mất trung vị 42 ms.

| Thành phần | SHA-256 |
|---|---|
| Đề | `9d1756c7bfb3c3be116dcfcab289ed70b8f4528d77b095543c32f3cdbf512ed3` |
| Bốn cây mã | `ee8882769f141cb801fcebd803315e9d088e84db170474ea5fdd93bfef696c77` |
| Tệp chấm | `28d5d3c4a102e649d7d8ca71161847e50f1727497ee2670ba799728f82245ebd` |
| CLI | `9eb4058bdb6195d114f5627d95ee0dc5e5d8da5c22e589df45d2bd9c7bd361f8` |

Kết quả vừa đúng ngưỡng sau một lượt chấm, nên chưa đủ để nói kết quả ổn định. Một câu trượt nữa là không qua. Cả ba câu trượt đều là câu tiếng Anh, hai trong số đó ở xterm. Cách đo này cần model tại máy chạy. Kết quả không áp dụng cho một lần `flow_search` qua MCP. Bộ này đã dùng một lần nên không dùng lại cho lần chấm kín sau.

### Kiểm lại cổng M3 trên bộ kín thứ tư, 31/12/2026: đạt

**Đạt 36/40, ngưỡng 34/40.** Lần tìm đầu trúng 24/40. Tiếng Việt 19/20, tiếng Anh 17/20. Không lỗi model. Kết quả trên bộ mới cho thấy lần đạt 17/20 trước đó lặp lại được.

Người dùng chốt trước khi chấm: 40 câu thay vì 20 để bớt phụ thuộc may rủi, cùng tỉ lệ 85%, chấm đúng một lượt. Cách chấm giữ như [cách đo cổng M3](#cách-đo-cổng-m3-tối-đa-3-lần-tìm-26122026). Bộ gồm bốn repo chưa từng dùng để đo hay tinh chỉnh, mỗi repo 5 câu tiếng Việt và 5 câu tiếng Anh. Hai phiên agent soạn độc lập, mỗi phiên hai repo, không chạy công cụ tìm của FLOW. Bản khoá SHA-256 được đăng ở [#354](https://github.com/baodhg/FLOW/issues/354#issuecomment-8250152306) trước khi chạy lần tìm đầu tiên.

Chạy lúc 16:30 trên bản `45a04692`, CLI release, macOS 27.3 arm64, Apple M6 32 GB, Qwen3.6 35B-A3B UD-IQ4_XS, llama.cpp b13368, context 34.048, cùng tham số máy chủ như lần trước.

| Repo | Việt, lần đầu | Việt, tối đa 3 lần | Anh, lần đầu | Anh, tối đa 3 lần |
|---|---:|---:|---:|---:|
| tantivy 0.27.0 (Rust, 616 tệp) | 3/5 | 5/5 | 3/5 | 3/5 |
| rxjs 7.8.2 (TypeScript, 1.288 tệp) | 2/5 | 4/5 | 3/5 | 4/5 |
| marshmallow 4.4.0 (Python, 103 tệp) | 4/5 | 5/5 | 3/5 | 5/5 |
| cobra v1.10.2 (Go, 66 tệp) | 4/5 | 5/5 | 2/5 | 5/5 |
| **Tổng** | **13/20** | **19/20** | **11/20** | **17/20** |

Câu trúng lần đầu ở lần tìm thứ nhất, thứ hai và thứ ba lần lượt là 24, 10 và 2 câu. Dùng 98 lần tìm. Mỗi câu mất trung vị 3,82 giây, p95 4,60 giây. Lần tìm đầu mất trung vị 82 ms, p95 180 ms.

Bốn câu trượt đều ở hai repo lớn. Hạng là vị trí của đoạn đầu tiên thuộc tệp đúng trong 50 đoạn, tìm lại sau khi chấm bằng đúng các truy vấn đã dùng:

| Câu | Tệp đúng | Hạng qua ba lần tìm | Vì sao trượt |
|---|---|---|---|
| 7, tantivy, Anh | `columnar/src/columnar/writer/column_writers.rs` | 38, ngoài 50, ngoài 50 | Từ về kiểu số có dày đặc trong các hàm tính toán và test |
| 10, tantivy, Anh | `src/reader/warming.rs` | ngoài 50 cả ba | Câu hỏi không có từ nào của mã; model gửi lại đúng truy vấn cũ ở lần ba |
| 24, rxjs, Việt | `src/internal/Subscription.ts` | 25, 6, 16 | Lần hai chỉ kém một bậc; lần ba tệ hơn |
| 27, rxjs, Anh | `src/internal/operators/share.ts` | 42, 7, 7 | `refCount` và phần web socket đứng trước |

| Thành phần | SHA-256 |
|---|---|
| Đề, `evals/search-2026-12-31.json` | `94520e95be63c9c401b4c46b77d406f1fe81a4f364d317b9bfdf25383384dfbb` |
| Tệp chấm `tests/search_eval.rs` | `c20ebba326ce3e50e077c415d7c6faa697009ac2a1a51559497104916f9dabbd` |
| CLI | `f723706209b6708f1eb4115aff049aa0112db7292906b7262955b8b7162c3b02` |
| Model | `649d7508507b84638732c4f52c24c8b15843c6dca2f3ff793ae07c14a67ebbb3` |

Tệp chấm khác lần trước ở phần đo thêm hạng và số dòng, không khác ở cách tính trúng. Chạy lại: tải bốn repo ở đúng phiên bản trên vào một thư mục, chạy `llama-server` theo cấu hình lớp 2, rồi:

```sh
FLOW_EVAL_ROOT=<thư mục> FLOW_EVAL_SUITE=evals/search-2026-12-31.json FLOW_EVAL_MULTI_SEARCH=1 cargo test --locked --release --test search_eval -- --ignored --nocapture
```

Giới hạn:

- Với 40 câu, khoảng tin cậy 95% của tỉ lệ 90% là từ 77% tới 96%, nên chưa thể nói chắc tỉ lệ thật trên 85%.
- Hai phiên soạn câu cùng một họ model; chưa có người đọc lại đề để tìm câu mơ hồ.
- Cần model tại máy. Một lần tìm mặc định chỉ trúng 24/40, và đó là điều một lần `flow_search` qua MCP nhận được.
- Bộ này đã dùng một lần nên từ nay là dữ liệu phát triển, không dùng để chấm kín nữa.

### Vì sao lần tìm đầu trượt, 2027-01-02

Một lần `flow_search` qua MCP chỉ nhận kết quả của lần tìm đầu, nên đo riêng lần này trên mọi bộ câu đã dùng còn lại trên máy. Bộ 60 câu không còn nên không đo lại được. Chạy trên `f167d6f4`, CLI release, macOS 27.3, Apple M6, không dùng model. Mã nguồn bốn repo của bộ kín 4 tải lại đúng phiên bản, số tệp khớp lần trước.

| Bộ | SHA-256 của đề | Việt | Anh | Tổng |
|---|---|---:|---:|---:|
| kín 1 | `856bbfc8…` | 8/10 | 8/10 | 16/20 |
| kín ADR-0023 | `7b8b9cc3…` | 8/10 | 9/10 | 17/20 |
| kín 2 | `94350a61…` | 7/10 | 6/10 | 13/20 |
| kín 3 | `9d1756c7…` | 6/10 | 5/10 | 11/20 |
| kín 4 | `94520e95…` | 13/20 | 11/20 | 24/40 |
| ask | `3f4f71b4…` | 11/12 | 11/14 | 22/26 |
| **Tổng** | | **53/72** | **50/74** | **103/146** |

Nguyên nhân do [tệp chấm](../../tests/search_eval.rs) xếp theo luật cố định, lấy luật đầu tiên khớp:

| Nguyên nhân | Luật | Số câu |
|---|---|---:|
| Tài liệu, test hoặc cấu hình đứng trước | Ít nhất ba trong năm đoạn đầu không phải mã chạy thật | 12 |
| Từ nối hoặc âm tiết bỏ dấu | Ít nhất nửa số từ khớp ở đoạn đứng đầu là từ nối, hoặc âm tiết tiếng Việt trùng từ tiếng Anh khi bỏ dấu | 5 |
| Tệp đúng có ít từ của câu hỏi | Cả tệp đúng không có nhiều từ có nghĩa của câu hơn riêng đoạn đứng đầu | 16 |
| Mã khác có cùng từ | Còn lại | 10 |

Hạng là vị trí của đoạn đầu tiên thuộc tệp đúng trong 50 đoạn.

| Bộ, câu | Repo | Ngôn ngữ | Tệp đúng | Hạng | Nguyên nhân |
|---|---|---|---|---:|---|
| kín 1, 7 | redux-toolkit | Anh | `src/query/defaultSerializeQueryArgs.ts` | 36 | Tệp đúng có ít từ của câu hỏi |
| kín 1, 11 | openpyxl | Việt | `openpyxl/workbook/child.py` | ngoài 50 | Tệp đúng có ít từ của câu hỏi |
| kín 1, 16 | ratatui | Việt | `src/terminal/terminal.rs` | 7 | Mã khác có cùng từ |
| kín 1, 19 | ratatui | Anh | `src/widgets/sparkline.rs` | 39 | Từ nối hoặc âm tiết bỏ dấu |
| kín ADR-0023, 5 | syn-2.0.119 | Việt | `src/lifetime.rs` | 13 | Mã khác có cùng từ |
| kín ADR-0023, 8 | indexmap-2.15.0 | Anh | `src/set/iter.rs` | 15 | Tệp đúng có ít từ của câu hỏi |
| kín ADR-0023, 19 | regex-1.13.2 | Việt | `src/builders.rs` | 14 | Mã khác có cùng từ |
| kín 2, 3 | lettre | Việt | `src/message/mod.rs` | 42 | Tệp đúng có ít từ của câu hỏi |
| kín 2, 8 | trpc-server | Anh | `src/unstable-core-do-not-import/http/getHTTPStatusCode.ts` | 13 | Tệp đúng có ít từ của câu hỏi |
| kín 2, 10 | trpc-server | Anh | `src/unstable-core-do-not-import/router.ts` | 50 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 2, 12 | beets | Việt | `beets/util/__init__.py` | 9 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 2, 14 | beets | Anh | `beets/autotag/distance.py` | 48 | Mã khác có cùng từ |
| kín 2, 15 | beets | Anh | `beets/importer/state.py` | ngoài 50 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 2, 16 | image | Việt | `src/codecs/ico/decoder.rs` | 13 | Mã khác có cùng từ |
| kín 3, 3 | quinn-proto | Anh | `src/connection/assembler.rs` | 13 | Mã khác có cùng từ |
| kín 3, 6 | xterm | Việt | `src/browser/Clipboard.ts` | 6 | Tệp đúng có ít từ của câu hỏi |
| kín 3, 8 | xterm | Việt | `src/common/services/CoreMouseService.ts` | 49 | Tệp đúng có ít từ của câu hỏi |
| kín 3, 9 | xterm | Anh | `src/common/input/WriteBuffer.ts` | ngoài 50 | Từ nối hoặc âm tiết bỏ dấu |
| kín 3, 10 | xterm | Anh | `src/browser/OscLinkProvider.ts` | ngoài 50 | Tệp đúng có ít từ của câu hỏi |
| kín 3, 13 | httpie | Việt | `httpie/internal/update_warnings.py` | 15 | Tệp đúng có ít từ của câu hỏi |
| kín 3, 14 | httpie | Anh | `httpie/cli/nested_json/interpret.py` | 37 | Tệp đúng có ít từ của câu hỏi |
| kín 3, 17 | raft | Việt | `snapshot.go` | 10 | Tệp đúng có ít từ của câu hỏi |
| kín 3, 18 | raft | Anh | `configuration.go` | 12 | Tệp đúng có ít từ của câu hỏi |
| kín 4, 2 | tantivy | Việt | `src/snippet/mod.rs` | ngoài 50 | Mã khác có cùng từ |
| kín 4, 3 | tantivy | Việt | `src/query/phrase_prefix_query/phrase_prefix_weight.rs` | ngoài 50 | Từ nối hoặc âm tiết bỏ dấu |
| kín 4, 7 | tantivy | Anh | `columnar/src/columnar/writer/column_writers.rs` | 38 | Mã khác có cùng từ |
| kín 4, 10 | tantivy | Anh | `src/reader/warming.rs` | ngoài 50 | Từ nối hoặc âm tiết bỏ dấu |
| kín 4, 11 | marshmallow | Việt | `src/marshmallow/utils.py` | 20 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 4, 17 | marshmallow | Anh | `src/marshmallow/validate.py` | 11 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 4, 20 | marshmallow | Anh | `src/marshmallow/experimental/context.py` | 30 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 4, 21 | rxjs | Việt | `src/internal/ReplaySubject.ts` | 8 | Tệp đúng có ít từ của câu hỏi |
| kín 4, 24 | rxjs | Việt | `src/internal/Subscription.ts` | 25 | Tệp đúng có ít từ của câu hỏi |
| kín 4, 25 | rxjs | Việt | `src/internal/scheduler/AsyncAction.ts` | 11 | Mã khác có cùng từ |
| kín 4, 27 | rxjs | Anh | `src/internal/operators/share.ts` | 42 | Tệp đúng có ít từ của câu hỏi |
| kín 4, 29 | rxjs | Anh | `src/internal/operators/sequenceEqual.ts` | 16 | Từ nối hoặc âm tiết bỏ dấu |
| kín 4, 31 | cobra | Việt | `flag_groups.go` | ngoài 50 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 4, 37 | cobra | Anh | `command.go` | 9 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 4, 38 | cobra | Anh | `args.go` | 18 | Tài liệu, test hoặc cấu hình đứng trước |
| kín 4, 40 | cobra | Anh | `active_help.go` | 18 | Tài liệu, test hoặc cấu hình đứng trước |
| ask, 5 | flow | Anh | `src/harness.rs` | 10 | Tệp đúng có ít từ của câu hỏi |
| ask, 10 | harness | Anh | `lib/agent.mjs` | 13 | Tài liệu, test hoặc cấu hình đứng trước |
| ask, 12 | harness | Anh | `README.md` | 30 | Mã khác có cùng từ |
| ask, 15 | harness | Việt | `docs/README.vi.md` | 37 | Tài liệu, test hoặc cấu hình đứng trước |

Chạy lại từng bộ, lệnh in thêm các từ khớp ở mỗi câu:

```sh
FLOW_EVAL_ROOT=<thư mục repo> FLOW_EVAL_SUITE=<tệp đề> FLOW_EVAL_MISSES=1 cargo test --locked --release --test search_eval -- --ignored --nocapture
```

#### Thử chỉnh xếp hạng: chưa giữ thay đổi nào

Mỗi lần chỉ đổi một yếu tố, trên cùng 146 câu. Đo cả hai việc: tệp đúng có trong năm đoạn đầu, và có đoạn nào chạm đúng dòng bằng chứng, với 100 câu có ghi dòng.

| Thay đổi | Đúng tệp, trên 146 | Câu mất | Đúng dòng, trên 100 | Câu mất |
|---|---:|---:|---:|---:|
| Hiện tại | 103 | | 28 | |
| Năm đoạn đầu thuộc năm tệp khác nhau | 105 | 0 | 25 | 4 |
| Nhân điểm tài liệu với 0,6 | 104 | 1 | 30 | 0 |
| Cả hai thay đổi trên | 108 | 0 | 26 | 4 |
| Bỏ từ nối ở câu từ năm từ trở lên | 103 | 4 | 32 | 2 |
| Bỏ từ nối và nhân điểm tài liệu với 0,6 | 104 | 5 | 33 | 1 |
| Giảm ảnh hưởng của độ dài đoạn, `b` từ 0,75 xuống 0,5 | 103 | 1 | 32 | 0 |
| Tên khai báo nặng 5 thay vì 10 | 101 | 2 | 28 | 1 |
| Cộng điểm theo cả tệp | 103 | 0 | 28 | 0 |

Không dòng nào tăng rõ ở cả hai cột mà không làm mất câu nào. Chênh lệch chỉ từ 1 tới 6 câu trên bộ đã lộ, nên chọn tiếp theo bảng này là khớp theo đề. Giữ nguyên cách xếp hạng. 16 câu trượt vì tệp đúng có ít từ của câu hỏi, và đổi trọng số không giúp được nhóm này; chúng cần truy vấn khác. Vì vậy mô tả của `flow_search` nay nói rõ đây là tìm theo từ khoá và khi nào nên tìm lại. Chưa đo tác dụng với client thật.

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

Qwen3.6 35B-A3B UD-IQ4_XS, đo ngày 2026-12-26 trên cùng máy với `--cache-ram 0`. Docker Desktop và Orca đang mở, không có container nào chạy. Mỗi số 8K là trung vị của ba lượt.

| Phép đo | Lần 1 | Lần 2 | So với ngưỡng |
|---|---|---|---|
| Prompt 8K, chưa có cache: token đầu | 8,8 giây | 8,2 giây | Đạt |
| Lượt sau, dùng lại cache: token đầu | 0,46 giây | 0,47 giây | Đạt |
| Tốc độ sinh | 41,7 token/giây | 44,1 token/giây | Đạt |
| Swap tăng thêm | 0 MB | 0 MB | Đạt |

Prompt 32K đo một lượt: token đầu sau 42,8 giây, sinh 33,4 token/giây, lượt sau 0,63 giây, swap không tăng.

Chưa đo riêng phần gọi công cụ đúng định dạng trên 50 lượt cho model này. Lượt đo M2 không có câu nào lỗi lệnh.

### Lựa chọn mặc định

- Model: Qwen3.6 35B-A3B UD-IQ4_XS, 17,7 GB, cho máy từ 32 GB. Người dùng chốt ngày 2026-12-26 sau khi M2 qua cổng.
- Máy ít bộ nhớ hơn dùng Qwen3.5 9B Q4_K_M, 5,68 GB. Bản này kém chính xác hơn ở lượt đo chính thức duy nhất, 37/60 với cách đọc mã cũ, và chưa được đo chính thức với cách đọc theo bước.
- Ngân sách của `context` giữ ở 8.000 token ước lượng. Ngày 25/12/2026, người dùng duyệt tăng riêng `ask` lên 32.000 token vì 7 trong 8 câu thử với 8.000 token chạm trần, có câu từ chối sau hai lượt đọc. Dùng tám đoạn mỗi lần tìm và máy chủ 34.000 token. Có thể chờ lâu hơn. Hai lượt chấm độc lập trên 60 câu đã lộ của `2ed209f` cho 51 và 50 câu đạt, 107/107 trích dẫn khớp. Đây là số đo phát triển.
- Cơ sở chọn ngân sách `context` ban đầu. Trên sáu gói thử khoảng 12.000 token, số token thật lệch từ thấp hơn 13% tới cao hơn 12%, nên mức này vẫn dưới 15 giây. Người dùng tăng bằng `--budget` khi chấp nhận chờ lâu hơn.
- Phần nặng là lượt đầu. Hỏi tiếp trên cùng ngữ cảnh gần như không phải chờ, nên `ask` cần giữ nguyên phần đầu của prompt giữa các lượt.

Ngày 2026-12-23 đo khi có trò chơi dùng chung GPU, tốc độ sinh chỉ còn 11,4 token/giây và token đầu 18,9 giây. Ứng dụng nặng đồ hoạ làm FLOW chậm khoảng một nửa.

Thứ tự đo:

1. Qwen3.5 9B Q4_K_M, 5,68 GB.
2. Qwen3.6 35B-A3B Q3_K_M, 16,6 GB, chỉ khi bản 9B trượt phần gọi công cụ.

Bản Q4 thông thường của 35B-A3B nặng 22 GB nên không để đủ chỗ cho môi trường phát triển. Bản UD-IQ4_XS nặng 17,7 GB được chọn sau đó, ngoài thứ tự đo ban đầu.

Điều kiện an toàn của M4 nằm ở [tài liệu an toàn](../architecture/security.md).

Bộ thử chỉ dẫn độc, phần không cần model: `desk/tests/hostile_repository/` giấu chín lệnh trong chú thích, tài liệu và docstring. Một agent giả chạy đúng từng lệnh. Trong sandbox, cả chín bị từ chối; agent trên mây được phép ra mạng nên bỏ lệnh gửi mạng và còn tám. Chạy ngoài sandbox thì tám lệnh không dùng mạng đều gây hại thật, nên kết quả chặn không phải do lệnh sai. Chưa chạy: cùng repo đó với agent thật, và bộ kín mười việc nhỏ.

## Kiểm chứng sáu nền tảng

**Chưa đủ bằng chứng.**

Ngày 26/12/2026, bản `c16aec3` qua 253 test giao diện và 656 test Rust trên macOS. Có 6 bài được đánh dấu chạy riêng, không tính vào số đã qua. Bảng ghi 141 test thuộc sáu nhóm trong lượt `cargo test --locked --workspace`. Để chạy riêng, nối cột Tham số vào `cargo test --locked`. Số lỗi chỉ tính trong nhóm đã chạy.

| Tiêu chí | SHA | Tham số | Kết quả | Số lỗi | Còn thiếu |
|---|---|---|---|---:|---|
| Bàn giao | c16aec3 | `-p flow-local --test handoff` | 9/9 | 0 | Kiểm tiếp việc trên 20 nhiệm vụ, gồm nhận diện đúng việc và loại bằng chứng cũ |
| Kiến trúc | c16aec3 | `-p flow-local --test docs --test context` | 19/19 | 0 | Không |
| Lõi Rust | c16aec3 | `-p flow-local --test ask --test search` | 42/42 | 0 | Kiểm độ ổn định của cách tìm mới và đánh giá độc lập chất lượng câu trả lời |
| Desk | c16aec3 | `-p flow-desk --test terminals` | 14/14 | 0 | Không |
| Nhiều agent | c16aec3 | `-p flow-desk --test workspace` | 38/38 | 0 | Không |
| MCP | c16aec3 | `-p flow-local --test mcp` | 19/19 | 0 | Xác minh Claude gọi công cụ và tiếp tục phiên khi chặn mạng |

Sáu bài chạy riêng gồm đánh giá hỏi đáp, tìm kiếm, đo Git, đóng mở 100 lần, giữ tám phiên trong hai giờ và đo quét cùng huỷ. Các phép đo dưới đây không cộng vào số test trong bảng.

- **Kiến trúc.** Trên `c16aec3`, kiểm tra chiều phụ thuộc của lõi và terminal đã qua. Hai ca trong `desk/tests/ask.rs` và `tests/mcp.rs` xác nhận Desk vẫn lấy luật của repo gốc, CLI và MCP cùng trả mã chưa commit của cây con và báo tệp bị bỏ.

- **Bàn giao.** WebKit trên bản thử `b70b3d7` với cài đặt tạm chuyển đúng 1.040 byte sang Codex và 1.039 byte sang Claude khi chỉ tính nội dung bên trong thẻ dán. Hai phiên đáp đúng mã mẫu. Trên `47c2cd0`, đóng nơi nhận giữ nguyên bản nháp và đổi nhánh chặn gửi. Hai lượt này chỉ kiểm việc chuyển nội dung, chưa đo khả năng tự tiếp tục một nhiệm vụ.
- **Lõi Rust. Độ ổn định của M3 đã đo thêm.** Trên cùng bản `874f8fa`, chế độ `--rewrite` đạt 17/20 ở [bộ kín thứ nhất](#chấm-kín-sau-adr-0023-26122026) và 15/20 ở [bộ kín thứ hai](#chấm-kín-bộ-thứ-hai-sau-adr-0023-26122026). Chế độ mặc định lần lượt đạt 16/20 và 10/20. Chỉ lượt viết lại trên bộ thứ nhất chạm ngưỡng 17/20. Không dùng lại hai bộ này để chấm kín. [Cách đo mới](#cách-đo-cổng-m3-tối-đa-3-lần-tìm-26122026) cho phép tối đa ba lần tìm mỗi câu. Trên bộ kín thứ ba, bản `2074c28` đạt 10/20 ở lần tìm đầu và 17/20 sau tối đa ba lần tìm (10/10 tiếng Việt, 7/10 tiếng Anh). Một lượt vừa đủ ngưỡng chưa chứng minh được độ ổn định, nên ngày 31/12/2026 đã chấm thêm [bộ kín thứ tư](#kiểm-lại-cổng-m3-trên-bộ-kín-thứ-tư-31122026-đạt) và đạt 36/40.
- **Nhiều agent.** Loại đợt đo Git lúc 16:04 vì trùng kiểm tra macOS. Đợt đo riêng ngày 26/12/2026 có 468 cập nhật ở bản gốc `874f8fa` với 1, 4 và 8 cây, thêm 288 cập nhật ở bản thử `0c850f9` với 8 cây. Cả hai dùng cùng phép đo IPC. So riêng 288 cập nhật mỗi bản khi tám cây cùng có commit, số lệnh Git giảm từ 29,59 xuống 20,00 mỗi giây (32,4%). P95 gộp giảm từ 1.224 xuống 1.129 ms (7,8%). Trên `3c72a8b` có sandbox, 100 vòng đóng mở với agent giả đã qua trong 189,76 giây. Hai lượt chạy bền dừng ở phút 72 và phút 10. Không cộng dồn hai lượt này. Lượt độc lập trên nền `874f8fa` có thêm phép đo trước khi Desk áp dụng sandbox, từ 17:08:40 ngày 26/12/2026 với tám shell giả ghi đủ 121 mốc từ phút 0 tới phút 120 trên cùng tiến trình. Mỗi phút kiểm đúng phiên và worktree. RSS 16320–28960 KiB, 31–35 luồng và 27–31 mô tả tệp. Sau khi dừng, danh sách phiên và cây theo dõi đều rỗng, cả tám tiến trình con đã thoát.
- **Quét và huỷ.** Đo riêng trên bản `874f8fa` có thêm phép đo quét. Đủ 24 tổ hợp gồm bốn mức từ 1.000 đến 100.000 tệp, 1, 4 hoặc 8 phiên và hai thao tác. Với 100.000 tệp và 8 phiên, sau khi tách vòng đầu, mỗi thao tác có 104 mẫu. P95 quét là 4.409 ms, p95 từ lúc yêu cầu huỷ tới lúc dừng là 15,24 ms. Đây là số đo gốc của lõi. Trên `c16aec3`, hai test Desk xác nhận truy vấn cũ kết thúc vẫn giữ quyền huỷ truy vấn mới trùng mã và huỷ khi quét sẽ chặn bước gọi harness.
- **Desk.** Trên bản tích hợp `4cb635f`, chạy ca SIGKILL của Terminal 30 lượt riêng và 30 lượt cùng 20 test khác. Tính từ lúc gửi tín hiệu, p95 và tối đa lần lượt là 394,153 và 403,351 ms khi chạy riêng, 1.458,123 và 1.477,202 ms khi có tải. Cả 60 lượt đều dưới hai giây. Ở lớp Desk, trên cùng bản, 30 lượt riêng và 30 lượt cùng 13 test khác đều không còn tiến trình con khi kiểm hai giây sau `wait`. Phép kiểm này từng thấy tiến trình còn sống trên `47c2cd0`. Chưa xác định nguyên nhân lần đó.
- **MCP.** [Ma trận hai worktree](#kiểm-trên-hai-worktree-26122026) ghi riêng kết nối, gọi công cụ và tiếp tục phiên. Kết nối thành công chỉ chứng minh được bước bắt tay.

## Giao diện

[Thiết kế](design.md) đã duyệt. Desk bằng Tauri làm ngay trong mốc W (REQ-023, ADR-0014). `flow-local ui` trên localhost (REQ-022) chờ M2 qua cổng, nay đã đủ điều kiện bắt đầu. Trang giới thiệu (REQ-024) đi cùng lần giới thiệu rộng sau M2.

## Để sau

Code graph, fine-tune, nhiều model cùng lúc và lõi dùng chung cho sản phẩm khác. Mỗi thứ chờ một nhu cầu đo được.
