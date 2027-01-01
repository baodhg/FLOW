# Số đo

Tệp này giữ các số đo và lần thử với agent thật đứng sau những lựa chọn trong [kiến trúc](overview.md), mỗi mục kèm ngày và điều kiện đo. Số đo của các mốc nằm ở [Lộ trình](../product/roadmap.md). Đây là số của bản mã lúc đo, không tự cập nhật theo mã; đo lại thì thêm mục mới.

## Mở nhiều PTY cùng lúc, 2026-12-26

Test 12 luồng mở 192 terminal: không khoá lỗi 4/30 lần chạy, có khoá 0/60. Vì vậy mỗi lần mở PTY đi lần lượt trong tiến trình.

## Tiến trình giao diện bị thu hồi, 2026-12-29

Thử trên macOS 27.3 với bản debug, thư mục nhà tạm và một shell in liên tục trong tab terminal. Giết tiến trình WebKit của cửa sổ thì Tauri tự nạp lại trang. Trước khi sửa, shell bị dừng và trang mở shell khác. Sau khi sửa, shell giữ nguyên mã tiến trình, không có shell thứ hai và trang mới gửi lại cỡ cho shell đó. Mỗi bản một lần. Agent chỉ kiểm bằng test IPC, chưa thử với CLI thật và chưa thử để máy ngủ qua đêm.

## Đọc lịch sử nhánh khi có commit dồn dập, 2026-12-26

Đo trên macOS arm64 với bài [đo IPC](../product/roadmap.md) ở tám cây, ba lượt mỗi bản, 96 commit mỗi lượt. Bản gốc `874f8fa` chạy 1.776 lệnh Git trong mỗi pha có commit dài 60 giây. Khi Desk dùng lại trạng thái nhánh và gộp hai lần gọi rev-parse, cả ba lượt đều chạy 1.200 lệnh. Giảm từ 29,59 xuống 20,00 lệnh/giây, giảm 32,4%.

Đủ 288 cập nhật mỗi bản. P95 gộp giảm từ 1.224 xuống 1.129 ms. P95 từng lượt trước là 1.272, 1.237, 1.192 ms và sau là 1.099, 1.142, 1.146 ms. Giá trị lớn nhất giảm từ 1.334 xuống 1.208 ms. Kết quả này dùng lượt xác nhận tách tải, cùng mã nền và cùng bài đo. Ở lượt thăm dò có tải khác, p95 gộp giảm từ 1.218 xuống 1.204 ms nhưng lượt đầu tăng 15,7%. Chưa kết luận độ trễ luôn giảm hay cần giới hạn thêm số tác vụ đồng thời.

## Bộ đo tài nguyên macOS, 2026-12-24 và 2026-12-26

Đo ngày 2026-12-24 trên Apple M6, bản release, máy đang có việc khác chạy, mỗi dòng một đến hai lần đo ngắn. RSS cộng Desk và các tiến trình WebKit của nó nên có thể tính trùng trang dùng chung.

| Trạng thái | Tiến trình | RSS (MiB) | CPU |
|---|---|---|---|
| Cửa sổ chính mở, bảng đóng | 4 | 189–192 | 0,6–1,6% |
| Cửa sổ chính mở, bảng mở ở CPU | 5 | 220 | 2,2% |
| Chỉ còn thanh menu | 2 | 93 | 1,0% |

Đo lại ngày 2026-12-26 khi thêm GPU, ổ đĩa và dải đo, cùng máy, trong 40 giây lúc màn hình khoá: tiến trình Desk 0,7% CPU, webview 0,3%, cộng `ioreg` khoảng 12 ms mỗi hai giây. Chưa đo lúc màn hình sáng và khi thẻ chỉ số đang mở.

Từ lúc bấm tới lúc bảng hiện: 0,17–0,56 giây, riêng lần mở đầu tiên 0,69 giây. Chưa đo lúc máy rảnh và chưa đo pin.

Đo ngày 2026-12-30 trên cùng máy, lúc máy đang có nhiều việc khác. Hai bản đóng gói chạy cùng lúc, mỗi bản một thư mục HOME, chưa có agent nào, cửa sổ không hiện. Bản cũ là `9fad08c3`; bản mới đọc GPU và ổ đĩa mỗi mười giây khi không ai xem, trang ngừng hỏi khi bị che và thanh menu vẽ ra ảnh.

| Phần | Bản cũ | Bản mới |
|---|---|---|
| Tiến trình con, chủ yếu là `ioreg` (% CPU, năm lượt 45–60 giây) | 1,3–1,6% | 0,5–0,8% |
| Tiến trình Desk (triệu lệnh CPU mỗi giây, bốn lượt 14 giây) | 46–51 | 25–31 |
| Tiến trình Desk (triệu chu kỳ mỗi giây, cùng bốn lượt) | 22–27 | 16–22 |

Phép đo ngày 2026-12-26 ghi `ioreg` theo thời gian chạy. Tính theo CPU trong lúc máy bận thì `ioreg` tốn hơn chính tiến trình Desk. Tỉ lệ CPU của tiến trình Desk dao động theo loại nhân macOS chọn, nên so bằng số lệnh và số chu kỳ. Lượt đo thứ sáu, ngay sau khi mở app, bản mới lên 1,1% ở tiến trình con; chưa rõ cửa sổ lúc đó có hiện không. Khi cửa sổ đang hiện thì nhịp `ioreg` như cũ. Chưa đo pin.

RAM theo ứng dụng lấy từ `top` thay cho RSS: ngày 2026-12-24 một `llama-server` là 6,4 GiB theo RSS và 9,0 GiB theo `top`.

## Gán dòng sửa cho phiên Claude Code

Ngày 2026-12-27, thử Claude Code 2.1.358 với Qwen3.5 9B qua cầu nối cục bộ, hai tab lần lượt sửa hai dòng của cùng tệp và một tab tạo thêm tệp. Desk giữ đúng dòng của mỗi tab. Thử lại với Qwen3.6 35B và thêm tab thứ ba sửa đè dòng đầu. Dòng đó chuyển sang tab thứ ba, tab đầu giữ lịch sử sửa và tệp đã tạo. Hai lượt đầu trên cấu hình mặc định trả HTTP 403. Khi bộ thử truyền rõ `CLAUDE_CONFIG_DIR` của hồ sơ Pro vào sandbox, Claude Code chạy qua PTY của Desk với hai model Anthropic. Haiku 5.5 sửa dòng 1 và tạo một tệp. Sonnet 5.6 sửa dòng 2 trên cùng tệp gốc. Sau cả hai lượt, `session_diff` trả đúng dòng cho từng phiên, tệp mới chỉ thuộc phiên Haiku và nội dung trên đĩa khớp. Bài thử dùng dữ liệu tự tạo, chưa kiểm tra việc Desk tự chọn hồ sơ.

Ngày 2026-12-28, hai phiên Claude Code 2.1.358 với Haiku 5.5 chạy cùng lúc trên một nhánh qua PTY của Desk, với tệp mẫu. Phiên đầu sửa song song hai tệp, `cd` vào thư mục con rồi sửa, dùng `sed` đổi một dòng, sửa lại chính tệp đó và tạo tệp trong thư mục chưa có. Phiên sau chạy hai agent con song song và sửa cùng tệp với phiên đầu. Mỗi phiên nhận đúng dòng của mình, khớp với `git diff`, không sót lần sửa nào. Dòng do `sed` đổi hiện là thay đổi bên ngoài ở cả hai phiên. Diff vẫn đọc được sau khi hai tiến trình thoát. Bài thử gọi trực tiếp lõi Desk, chưa thao tác trong cửa sổ Desk.

## Gán dòng sửa cho phiên Codex

Ngày 2026-12-29, hai phiên Codex 0.180.0 với `gpt-6-luna` chạy cùng lúc trên một nhánh qua PTY của Desk, mỗi phiên sửa một dòng của cùng tệp mẫu. Sau đó commit, sang nhánh mới và phiên đầu sửa thêm một dòng. Mỗi phiên nhận đúng dòng của mình ở đúng nhánh, không sót lần sửa nào. Trước khi có bước đối chiếu này, cả ba lần sửa đều bị dừng theo dõi. Một phiên khác tạo tệp, thêm dòng cuối, xóa tệp rồi chuyển tệp kèm sửa, cả bốn thao tác đều được xác minh. Bài thử gọi trực tiếp lõi Desk, chưa thao tác trong cửa sổ Desk.

## Bản thử 0.1

Bản thử 0.1 (Rust và Python) và bản thử TypeScript là nguồn ý tưởng, không sao chép mã. FLOW giữ lại việc tách tên định danh, lọc phạm vi trước khi xử lý và từ chối chuyển hướng. Bảng ghi ngày 2026-12-23, đo trên một backend 1.422 tệp.

| Vấn đề ở bản 0.1 | Đo được | Cách xử lý |
|---|---|---|
| Chỉ nhận danh sách đuôi tệp cố định | Không thấy schema cơ sở dữ liệu và tệp cấu hình | Nhận mọi tệp văn bản, giới hạn tệp dữ liệu lớn |
| Cắt đoạn ở 2.400 ký tự | 7.739 trên 215.761 dòng không bao giờ được tìm | Lập chỉ mục trọn dòng |
| Bỏ cả tệp khi có một chuỗi giống bí mật | 14 tệp biến mất | Che đúng dòng đó |
| Benchmark dùng prompt ngắn ở mọi mức context | Không đo được tốc độ đọc prompt dài | Prompt đúng số token yêu cầu |

## Terminal qua tiến trình giữ phiên, 2026-12-29

Đo trên Apple M6, macOS 27.3, bản release, bằng `cargo test --release -p flow-terminal --test host -- --ignored --nocapture`. Mỗi cách gõ 2.000 ký tự vào `cat` và đọc 64 MiB, chạy một lần. Orca và các phiên agent khác vẫn đang chạy.

| Cách chạy | Gõ tới khi nhận lại, p50 | p95 | p99 | Thông lượng |
|---|---:|---:|---:|---:|
| Cùng tiến trình | 13,4 µs | 20,8 µs | 29,0 µs | 134 MiB/s |
| Tiến trình giữ phiên | 18,8 µs | 27,2 µs | 31,5 µs | 127 MiB/s |

Số đo không gồm phần vẽ của trang và IPC của Tauri. Đo trước khi bỏ hạn chờ khỏi các yêu cầu thường.

Treo tiến trình giữ phiên của Desk thật (bản debug, thư mục nhà tạm) 66 giây rồi cho chạy tiếp, mỗi bản một lần: bản có hạn chờ 60 giây cho mọi yêu cầu mất phiên, bản chỉ đặt hạn cho yêu cầu dừng giữ nguyên phiên. Chưa thử với máy ngủ qua đêm.

Đo lại cùng ngày trên `051bd74`, sau khi agent và terminal sống qua lần thoát Desk, cùng máy và cùng lệnh, ba lượt:

| Cách chạy | Gõ tới khi nhận lại, p50 | p95 | p99 | Thông lượng |
|---|---:|---:|---:|---:|
| Cùng tiến trình | 7,5–11,8 µs | 10,6–18,2 µs | 14,2–22,6 µs | 135–137 MiB/s |
| Tiến trình giữ phiên | 18,4–18,7 µs | 26,1–27,3 µs | 31,6–32,7 µs | 121–124 MiB/s |

Bản release đặt trong một `FLOW.app` tạm, thư mục nhà tạm, một terminal, bốn lần mở. RAM lấy bằng `footprint` ba giây sau khi shell chạy.

| Phần | Đo được |
|---|---:|
| Tiến trình giữ phiên | 2,9–3,0 MB |
| Tiến trình canh | 2,8 MB |
| Tiến trình Desk, không gồm webview | 55–56 MB |
| Từ lúc mở Desk tới khi shell chạy, phải tạo và ký bản sao FLOW Agents | 1,36 giây |
| Từ lúc mở Desk tới khi shell chạy, bản sao đã có | 0,41–0,45 giây |

Với bản debug trong `FLOW.app` tạm, dừng Desk bằng `SIGTERM`, `SIGKILL` và thay binary rồi mở lại: shell vẫn là tiến trình cũ, không có shell mới. Claude Code 2.1.358 với Haiku 5.5, chạy bằng `claude -p` không có công cụ, đang trả lời dở thì Desk thoát hai giây rồi mở lại: vẫn cùng tiến trình, câu trả lời đủ và mã thoát 0. Bài thử Claude gọi lõi Desk qua IPC giả lập, chưa thao tác trong cửa sổ Desk.

Thử tiếp cùng ngày trên `17f7abb`:

- Claude Code 2.1.358 tương tác với Haiku 5.5, không có công cụ, trong một thư mục người dùng đã tin cậy: đang trả lời dở thì Desk thoát hai giây rồi mở lại. Vẫn cùng tiến trình, câu trả lời đủ, và câu hỏi tiếp theo về nội dung cũ được trả lời đúng. Bài này cũng gọi lõi Desk qua IPC giả lập.
- Bản phát hành đóng gói, thư mục nhà tạm, một shell: thoát bằng yêu cầu của macOS như khi thoát từ Dock, thay cả `FLOW.app` rồi mở lại, và treo tiến trình giữ phiên 20 giây. Cả ba lần shell vẫn là tiến trình cũ, không có shell mới. Đóng shell rồi thoát thì không còn tiến trình, socket hay việc `launchd`.
- Antigravity CLI 1.6.4 dừng ở màn hình chào lần đầu nên chưa thử được qua lần thoát.

- Gập máy thật từ 18:58:59 đến 19:02:22, Desk đã thoát từ trước, một shell ghi giờ mỗi 5 giây trong tiến trình giữ phiên. Mở máy thì shell chạy tiếp ngay, mở lại Desk thì nối đúng phiên và không có shell mới.
- Lần đầu mở phiên trong `~/Desktop`, macOS hỏi quyền cho FLOW Agents và shell chờ tới khi có trả lời, lần này 25 giây.

Chưa thử: Codex, Antigravity, agent đang gọi mạng đúng lúc máy ngủ, máy ngủ nhiều giờ, đăng xuất thật.

## Đầu ra của terminal bị khuất, 2026-12-30

Cùng máy, lúc máy đang bận. Hai bản đóng gói chạy cùng lúc, mỗi bản ba terminal nằm trong khung thu gọn. Mỗi terminal chạy một chương trình giả agent: vẽ lại dòng trạng thái mười lần mỗi giây, mỗi giây in 20 dòng màu. Bản cũ là `9fad08c3`. Số dưới đây là phần tăng thêm so với lúc ba terminal đứng yên, trung vị của ba lượt 8 giây, tính cả tiến trình giữ phiên và webview.

| | Bản cũ | Gộp khi bị khuất |
|---|---|---|
| CPU (% của một nhân) | 5,2% | 2,6% |
| Triệu lệnh mỗi giây | 80 | 48 |

Phần lớn còn lại là trang đọc nội dung chữ. Mở lại khung thì chữ mới nhất hiện sau 32 ms, đo một lần trong Chrome. Terminal đang hiện không đổi cách gửi. Chưa đo với agent thật.

## Cập nhật giao diện khi phát triển (2026-12-30)

Đo bằng `npm run web` với repo FLOW trên Apple M6 32 GB, trình duyệt Chrome 159, mỗi mục một lần đo. Thời gian tính từ lúc lưu tệp.

| Thay đổi | Thời gian | Kết quả |
|---|---:|---|
| Một tệp CSS | 72 ms tới khi kiểu mới tải xong | Trang không tải lại |
| Một tệp TypeScript | 177 ms tới khi trang vẽ lại | Terminal nối lại đúng phiên |
| Một tệp Rust của Desk | 3,8 giây tới khi trang mở lại, gồm 2,4 giây biên dịch | Biến đặt trong shell trước đó vẫn còn |

Một lệnh từ trang tới lõi rồi về mất 0,4 ms (trung vị của 30 lượt `current_folder`). Dựng app đóng gói từ cùng mã mất 28 giây, chưa tính thoát và mở lại app.

## Tranh chấp giữa các phiên và phục hồi, 2026-12-30

Đo trên macOS 27.3 arm64. Cây thử ghép lần lượt các thay đổi `5ef4ba0c`, `14d971ab`, `781eb04c`, `f11453cc`, `5bdea096` lên `77e48477`. Cây này đã qua 459 ca UI, kiểm kiểu, dựng UI, fmt, clippy và bộ test workspace với cấu hình mặc định. Những ca đánh dấu bỏ qua vẫn chưa chạy trong lượt này.

| Phép thử | Kết quả và phạm vi |
|---|---|
| [Desk Web](../../web/src/main.rs) trên Chrome với thư mục nhà và repo tạm, qua cầu nối của trang | Sau khi Git stage bản thứ hai, bỏ stage theo mã bản đầu bị từ chối và index vẫn chứa bản thứ hai. Đọc lại rồi bỏ stage thành công. PTY chạy `cat` chỉ hiện lại chữ, lệnh dán trả false. |
| [Ghi Git](../../tests/git_write.rs) khi có agent khác | Trước sửa đã tái hiện cả bỏ nhầm bản stage mới và ghi ngược sau khi agent commit. Sau sửa cả hai ca giữ nguyên nội dung mới. |
| [MCP](../../tests/mcp.rs) khi Git đổi giữa hai lệnh | Đổi cờ bỏ qua ở một tệp và mã đối tượng index ở tệp khác trong lúc đọc. Hai tệp trả trạng thái chưa xác định, tệp thứ ba vẫn được xác nhận sạch. |
| [Tiếp quản](../../terminal/tests/host.rs) trong lúc gửi | Tin ghi, dừng và đóng chưa nhận đủ bị từ chối sau tiếp quản. Khi PTY đầy, lượt ghi 256 KiB đã được nhận vẫn hoàn tất, byte do Desk kế tiếp ghi nằm cuối. Ca giết Desk bằng SIGKILL rồi nối lại giữ nguyên PID của shell và host. |

### Cạn descriptor

Chạy ba lượt bộ lọc `cargo test --locked -p flow-terminal --test host descriptor -- --nocapture` trên `5bdea096`. Mỗi tình huống chạy trong tiến trình con có giới hạn 64 descriptor. Giữ kết nối đọc đang chờ, mở tệp tới khi gặp EMFILE rồi cho 8 yêu cầu hỏi trạng thái cùng chờ. Đồng hồ bắt đầu ngay trước khi nhả descriptor hoặc rời Desk và dừng khi nhận đủ 8 kết quả. Kiểm thêm đúng PID của host, PID của phiên và đọc được nội dung gửi sau đó.

| Tình huống | Lượt 1 | Lượt 2 | Lượt 3 |
|---|---:|---:|---:|
| Thời gian giữ trước khi nhả | 1.201 ms | 1.204 ms | 1.203 ms |
| Nhả descriptor tới lúc cả 8 yêu cầu thành công | 16 ms | 8 ms | 23 ms |
| Thời gian giữ trước khi rời Desk | 1.203 ms | 1.205 ms | 1.205 ms |
| Rời Desk tới lúc cả 8 yêu cầu báo ngừng chờ | 24 ms | 18 ms | 22 ms |

Chưa đo tải kéo dài hàng giờ, giới hạn số yêu cầu đồng thời hoặc ENFILE toàn hệ thống. Số đo hủy không bao gồm thời gian nối lại.

### Nối lại qua PTY

Dùng chương trình thử tạm gọi trực tiếp `Supervisor::hosted`, mở PTY, rời sau khoảng 350 ms rồi tạo supervisor mới và nhận lại phiên. Các lượt chạy dùng thư mục tạm tách khỏi dự án, không đưa mã dự án vào lời nhắc. Kiểm mã phiên, PID host và PID tiến trình trong PTY.

- Codex CLI 0.180.0 chạy `exec` ở chế độ chỉ đọc và phiên tạm, ghép đúng ba phần của chuỗi mẫu sau khi nối lại. Lượt dùng thư mục cấu hình mặc định bị dịch vụ từ chối. Lượt dùng thư mục Codex đã cấu hình trên máy thành công, mã thoát 0.
- Claude Code 2.1.358 chạy `-p` với công cụ bị tắt. Ban đầu môi trường tối giản không nhận đăng nhập. Sau khi bổ sung thông tin người dùng hệ điều hành, dịch vụ báo tài khoản không có quyền dùng Claude Code theo gói hiện tại. Giữ được PID nhưng chưa nhận được câu trả lời thành công.
- Dừng riêng host thử bằng SIGSTOP trong 3 giây rồi SIGCONT, nối lại và đọc được chuỗi gửi qua `cat` đã tắt echo. Chưa thử cho máy ngủ và đánh thức thật.
- Thử lần lượt client mới với host `e97cba50` và client `e97cba50` với host mới. Cả hai chiều đều nhận lại cùng phiên và truyền được chuỗi qua PTY. Hai bản đều dùng giao thức phiên bản 1, bản cũ chưa có số lượt giữ.

Các lượt chạy CLI thật kiểm đường PTY và việc nối lại. [Bài kiểm cầu nối Codex](../../desk/tests/codex_stdio.rs) dùng PTY thật và chương trình giả lập phía bên kia. Chưa thử trọn đường từ nút Giao việc tới câu trả lời của hai agent tương tác trên mây.

## Trình duyệt ngừng đọc bản web, 2026-12-30

Thử trên macOS 27.3 arm64, Chrome 159, bản debug, thư mục nhà và repo tạm, một lượt. Trang mở bảy terminal trong tiến trình giữ phiên, mỗi terminal in 20 MB, rồi luồng chính của trang bị vòng lặp chiếm 20 giây.

- Lõi báo trang ngừng đọc và đóng kết nối ở khoảng giây 14 đến 16 của lượt theo dõi, khi còn 220.291 byte chưa đọc. Trong lúc trang treo, RSS của lõi nằm giữa 138,6 và 140,9 MB.
- Chạy lại được thì trang tự tải lại. Mở lại cùng tab nhận đúng mã phiên, shell giữ nguyên PID và biến đã đặt, dòng in cuối vẫn còn và số byte bị bỏ được báo.
- Trước khi sửa, [bài kiểm](../../web/tests/server.rs) gửi 16 MB cho một kết nối không đọc: sau 10 giây lõi vẫn chưa nhận ra trang đã ngừng.

Chưa thử: tab bị trình duyệt đóng băng, máy ngủ, Safari.

## Nhiều Desk tranh nhau tiến trình giữ phiên, 2026-12-30

Đo trên Apple M6, macOS 27.3 arm64, bản debug, thư mục tạm. Các ứng dụng khác vẫn chạy, nên độ trễ chỉ đúng cho lượt đó. Cách chạy ở [CONTRIBUTING](../../CONTRIBUTING.md), mục Expensive tests; mã ở [bài thử tải](../../terminal/tests/load.rs).

### Bài thử tải 30 giây có sẵn

`cargo test --locked -p flow-terminal --test load -- --ignored --nocapture` trên `9ae993d1`, ba lượt, cả ba đạt. Mỗi lúc sáu Desk, khoảng nửa số Desk bị SIGKILL.

| Lượt | Desk | Terminal | Dòng nhận đủ | Trả lời p50 | p95 | p99 |
|---|---:|---:|---:|---:|---:|---:|
| 1 | 141 | 112 | 206.332 | 129 µs | 204 µs | 264 µs |
| 2 | 148 | 88 | 302.120 | 132 µs | 210 µs | 279 µs |
| 3 | 148 | 120 | 232.358 | 132 µs | 222 µs | 368 µs |

### Lỗi tìm được: Desk cũ đang chờ làm Desk sau không nhận được phiên

Lượt đọc đầu ra của Desk cũ giữ quyền suốt thời gian chờ, nên Desk sau phải đợi hết lượt đó: 9,8 giây trong bài kiểm lặp lại lỗi. Nay lượt chờ chia thành từng đoạn tối đa 300 ms và Desk cũ bị từ chối ngay khi có Desk mới xin nhận. [Bài kiểm](../../terminal/tests/host.rs) đỏ trước khi sửa và chạy trong CI.

### Cạn descriptor và thay nhau giữ phiên

Bài kiểm chạy trong CI: 10 vòng, mỗi Desk là một tiến trình con giới hạn 64 descriptor, xen kẽ SIGKILL và rời bình thường. Mã phiên, PID shell và PID tiến trình giữ phiên không đổi, các dòng đủ và đúng thứ tự, lượt ghi của Desk cũ bị từ chối. Bốn lượt chạy song song đều đạt, mỗi lượt khoảng 3,2 giây.

### Tải kéo dài 10 phút

`FLOW_TERMINAL_LOAD_SECONDS=600 cargo test --locked -p flow-terminal --test load -- --ignored --nocapture nhiều_desk`, sáu Desk cùng lúc, tối đa 144 terminal, lấy mẫu mỗi 50 giây. Đạt sau 607 giây.

| Phần | Đo được |
|---|---:|
| Desk đã chạy | 2.079 |
| Terminal đã mở, đã đóng, còn giữ | 4.385, 4.242, 143 |
| Tiến trình giữ phiên và canh | 94–132 |
| Tổng RSS của chúng, có tính lặp phần dùng chung | 538–794 MiB |
| RSS của tiến trình lớn nhất | 7,2 MiB |
| Tổng descriptor, nhiều nhất ở một tiến trình | 893–1.064, 28 |

| Độ trễ | Số lần | p50 | p95 | p99 | Lớn nhất |
|---|---:|---:|---:|---:|---:|
| Trả lời một dòng | 843.787 | 0,09 ms | 0,22 ms | 0,95 ms | 66 ms |
| Desk sau nhận lại phiên | 1.588 | 5,9 ms | 248 ms | 390 ms | 606 ms |
| Hủy lượt chờ | 1.012 | 250 ms | 254 ms | 255 ms | 263 ms |

Không có dòng, phiên hay quyền giữ nào sai. RSS và descriptor đi theo số tiến trình, không tăng dần qua 11 mẫu.

Hai lượt dài trước đó không dùng làm kết quả. Lượt đầu bị dừng tay ở khoảng 205 giây vì bài thử chưa giới hạn số terminal và đã giữ 310. Lượt hai chạy đủ 10 phút nhưng báo một dòng bị đếm hai lần. Bài thử khi đó đặt tên dòng theo PID, mà PID trên máy quay vòng trong vài phút, nên nhiều khả năng hai Desk trùng tên; dữ liệu lượt đó không còn để chứng minh. Từ lượt ba mỗi Desk có tên ngẫu nhiên và lỗi không xuất hiện lại.

Chưa thử: tải nhiều giờ, hơn sáu Desk hoặc 144 terminal, ENFILE toàn hệ thống, tải kéo dài trên Linux.

## Đọc model từ bản ghi agent, 2026-12-31

Đo trên Apple M6, macOS 27.3, bản release, ba lượt, bằng `cargo test --release -p flow-local --lib đo_một_lượt -- --ignored --nocapture`. Mỗi loại là một tệp 32 MB dựng sẵn; mỗi lượt đọc tối đa 8 MB.

| Nội dung tệp | Một lượt đọc 8 MB | Không có gì mới |
|---|---:|---:|
| Toàn câu trả lời khoảng 0,3 KB, dòng nào cũng phải phân tích | 19 tới 36 ms | dưới 0,1 ms |
| Toàn câu trả lời khoảng 3 KB | 3,2 tới 3,6 ms | dưới 0,1 ms |
| Dòng khác loại, 3 KB | 1,6 tới 1,8 ms | dưới 0,1 ms |
| Một dòng dài 32 MB | 2,4 tới 2,5 ms | dưới 0,1 ms |

Vòng theo dõi tài nguyên chạy mỗi 2 giây trên luồng riêng, đọc model sau khi đã lấy mẫu máy; luồng của terminal không chờ việc này. Tồn 32 MB với một phiên thì theo kịp sau bốn nhịp, khoảng 8 giây; trong lúc đó giao diện ghi model là giá trị gần nhất, chưa xác nhận lại.

Mọi phiên cộng lại chỉ đọc 8 MB nội dung mỗi nhịp. Người dùng chốt trần này ngày 2026-12-31; trước đó mỗi phiên luôn được ít nhất 2 MB nên năm phiên đã đọc 10 MB và 40 phiên có thể đọc 80 MB. Phiên lâu chưa được đọc đi trước, nên khi N phiên cùng tồn đọng, mỗi phiên tới lượt trong tối đa N/4 nhịp làm tròn lên. Phiên không có gì mới không tốn lượt. Đo cùng máy, bản release, ba lượt mỗi dòng, mỗi phiên tồn 8 MB toàn câu trả lời ngắn, là loại dòng tốn thời gian nhất:

| Phiên cùng tồn 8 MB | Số nhịp để theo kịp | Đọc nhiều nhất mỗi nhịp | Một nhịp, trung vị | Nhịp lâu nhất | Nhịp không có gì mới | Bộ nhớ đỉnh của tiến trình đo |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1 | 8 MB | 28,8 tới 54,7 ms | 54,7 ms | dưới 0,1 ms | 11,1 MB |
| 5 | 6 | 8 MB | 28,7 tới 29,6 ms | 30,4 ms | dưới 0,1 ms | 11,3 MB |
| 40 | 41 | 8 MB | 29,3 tới 30,1 ms | 30,7 ms | 0,4 ms | 11,5 MB |

Chạy lại bằng `FLOW_MODEL_SESSIONS=40 cargo test --release -p flow-desk --lib đo_một_nhịp -- --ignored --nocapture`. Bốn mươi phiên cùng tồn 8 MB cần khoảng 82 giây để theo kịp. Trần chưa gồm phần nhỏ để nhận ra tệp: tối đa khoảng 0,5 KB mỗi phiên để biết bản ghi có bị thay không, tệp phiên của Claude tối đa 64 KB, và dòng đầu của mỗi bản ghi Codex mới gặp.

Ngưỡng chọn theo bản ghi thật trên máy này, chỉ đo độ dài: 203 tệp Claude và 250 tệp Codex. Dòng dài nhất 4,8 MB, nhưng dòng có model dài nhất là 162 KB; hai dòng model liền nhau cách xa nhất 12,2 MB. Vì vậy dòng trên 1 MB bị bỏ qua và chỉ xét 32 MB cuối.

Giới hạn: nếu dòng đổi model dài hơn 1 MB thì FLOW không thấy lần đổi đó tới dòng model kế tiếp. Chưa đo với nhiều phiên agent thật cùng ghi nhanh.

## Ngủ qua đêm, 2026-12-31

Apple M6, macOS 27.3, cửa sổ native, bản debug từ nhánh của [#342](https://github.com/baodhg/FLOW/pull/342), thư mục nhà và repo tạm, một lượt. Tiến trình giữ phiên do `launchd` khởi chạy. Ba phiên thật: Claude Code 2.1.358 (`haiku`, effort `low`), Codex CLI 0.180.0 và Antigravity CLI 1.6.6. Người dùng gập máy; máy chạy pin gần cả đêm.

| Mốc | Kết quả |
|---|---|
| 01:19:42 | Claude nhận việc viết truyện 4.000 từ |
| 01:20:03 | Máy ngủ khi Claude đang viết |
| 01:20:03 tới 13:09:19 | Ngủ tổng cộng 11 giờ 45 phút. macOS tự thức ngắn nhiều lần, nên quãng ngủ liền dài nhất là 17,9 phút |
| 01:35:27 | Trong lần tự thức đầu tiên, Claude tự dừng: "API Error: Your computer went to sleep mid-response". Giữ được 1.792 từ, thiếu dòng đánh dấu |
| 13:09 | Desk (44695), tiến trình giữ phiên (45250), trình canh (45307), agy (45306), Claude (52508) và Codex (52800) đều cùng PID và giờ bắt đầu |
| 13:10 tới 13:13 | Cả ba agent trả lời đúng câu hỏi về việc đã giao trước khi ngủ. Claude nêu đúng tên con phà trong truyện và biết câu trả lời trước bị cắt ở chữ nào |

Phiên sống qua đêm, còn câu trả lời đang viết thì không: kết nối tới nhà cung cấp đứt và CLI không tự viết tiếp. Lượt ngủ 7 phút ngày 2026-12-30 thì viết xong được.

Lượt này làm lộ ba lỗi của FLOW, sửa ngay sau đó và chưa thử lại bằng một lần ngủ mới:

- FLOW coi lỗi của Claude là câu hỏi đang chờ nên không cho giao việc. Lần đầu phải gõ thẳng vào terminal.
- Dòng trả lời bị cắt không có effort, nên FLOW xoá mất effort `low`.
- Codex đang rảnh vẫn vẽ lại con trỏ khoảng 60 giây một lần: đo riêng 200 giây có ba lần, mỗi lần 43 byte và không có chữ. FLOW đoán đó là một lượt mới, nên thêm một mục "đang chờ" vào hộp tin mỗi phút.

## Nơi mở lệnh kết thúc và giao việc cho agy, 2026-12-31

Apple M6, macOS 27.3, bản debug từ nhánh của [#342](https://github.com/baodhg/FLOW/pull/342), thư mục nhà và repo tạm, một lượt.

`npm run web` chạy dưới một tiến trình cha do phép thử điều khiển, mở một phiên Claude Code 2.1.358 thật. Lý do kết thúc đọc bằng `kqueue` với `NOTE_EXITSTATUS`, không suy đoán. Nhãn môi trường của tiến trình cha có mặt ở cả tiến trình giữ phiên và agent.

| Lúc | Việc | Tiến trình giữ phiên (67541) | Claude (67542) |
|---|---|---|---|
| 00:35:12.913 | Tiến trình cha kết thúc bình thường | Cùng PID | Cùng PID |
| 00:35:15.244 | Đóng Desk web | Cùng PID, chuyển sang thuộc `launchd` | Cùng PID |
| 00:35:18.278 | Giả lập nơi mở lệnh dọn tiến trình mang nhãn của nó: gửi SIGTERM vào tiến trình giữ phiên | Kết thúc bởi tín hiệu 15 | Kết thúc lúc 00:35:18.774, mã 0 |
| 00:35:18.961 | Trình canh dọn xong rồi thoát, mã 0 | | |

Kết quả khớp lượt hỏng ngày 2026-12-30 ở mục dưới: tiến trình cha kết thúc không làm mất phiên, việc dọn theo nhãn thì có. Lượt này cho thấy cơ chế là đủ để gây ra kết quả đó; tín hiệu thật của lượt trước vẫn không có bản ghi. FLOW không hứa giữ phiên trong trường hợp này, xem [Phiên sống tới khi nào](overview.md#phiên-sống-tới-khi-nào).

Để lại một socket không ai nghe rồi mở Desk web: hộp "Some sessions could not be restored" hiện với lý do FLOW Agents đã dừng, và socket được xoá.

Trong cửa sổ native, tiến trình giữ phiên do `launchd` khởi chạy:

| Phép thử | Kết quả |
|---|---|
| Giao việc cho Antigravity CLI 1.6.6 khi nó hỏi có tin thư mục không | FLOW không nhấn Enter và nói agent chưa hiện nội dung dán |
| Tin thư mục rồi giao lại | Dán đủ, gửi, trả lời đúng. Ký tự Enter do công cụ trợ năng gửi vào ô nhập |
| Đóng cửa sổ khi agy đang chạy, mở lại | Phiên còn nguyên |
| `/clear` trong Claude | Model hiện mờ, chưa xác nhận lại |
| `/new` trong Codex 0.180.0 | Codex giữ bản ghi cũ mở và chỉ tạo bản ghi mới ở lượt đầu. FLOW theo bản ghi mới từ lượt đó; trước đó vẫn ghi model cũ là đang dùng |

## Giao việc và vòng đời phiên với agent thật, 2026-12-30

Thử một lượt trên Apple M6, macOS 27.3 arm64, bản debug, thư mục nhà và repo tạm, tài khoản đang đăng nhập, câu hỏi không chứa mã. Các phiên chạy trên mã của `0b845825`; bản native cũ là `e97cba50`. Giao việc bằng nút của Desk trong [bản web](../decisions/ADR-0030-desk-in-browser-for-development.md) trên Chrome 159.

### Từ nút giao việc tới câu trả lời

| Agent | Chế độ | Khi agent hỏi có tin thư mục không | Gửi việc | Kết quả |
|---|---|---|---|---|
| Claude Code 2.1.358 | Tương tác, hỏi trước khi làm | FLOW không nhấn Enter, báo agent chưa hiện nội dung dán, giữ bản nháp | Dán đủ, người dùng nhấn Enter | Trả lời đúng |
| Antigravity CLI 1.6.5 | Tương tác | Như trên | Dán đủ, người dùng nhấn Enter | Trả lời đúng |
| Codex CLI 0.180.0 | Tương tác | Như trên | Dán đủ, người dùng nhấn Enter | Trả lời đúng ở lượt thử sau, bằng tài khoản còn hạn mức |
| Codex CLI 0.180.0 | Cầu nối của FLOW | Desk hỏi trước khi mở, người dùng bấm bắt đầu | FLOW tự gửi và báo đã gửi | Trả lời đúng ở lượt thử sau, bằng tài khoản còn hạn mức |

Lượt đầu, cả hai dòng Codex bị chặn vì tài khoản hết hạn mức; lỗi hiện ra trong phiên. Lượt sau chạy trên mã của `62065604`, model `gpt-6-luna`, effort `low`, phiên mới. Phiên đang mở không tự đổi sang tài khoản khác; đổi tài khoản thì phải mở phiên mới.

Các trường hợp chỉ nhận một phần, đang hỏi hoặc đổi cuộc trò chuyện khi dán được giữ bằng bài kiểm tất định ở [giao việc](../../ui/src/agentWorkflow.test.ts), [nhận ra nội dung dán](../../desk/src/paste_echo.rs) và [cầu nối Codex](../../desk/tests/codex_stdio.rs). Với CLI thật chỉ quan sát được trường hợp đang hỏi.

### Khởi động lại, treo và ngủ

Bốn phiên của lượt đầu cùng nằm trong một tiến trình giữ phiên. Mã phiên, PID của tiến trình giữ phiên (4392) và của bốn agent (4396, 23114, 28649, 75156) giống nhau trước và sau mọi bước của lượt đó. Hai dòng cuối bảng dùng tiến trình giữ phiên khác (67638); PID của nó và của các agent cũng không đổi.

| Bước | Nội dung cũ | Việc gửi sau đó |
|---|---|---|
| Dừng lõi web rồi mở lại | Còn đủ | Claude và Antigravity nhớ câu trước, trả lời đúng |
| Mở bản native cũ, thoát, rồi mở bản native mới nhiều lần | Ảnh cửa sổ của cả hai bản hiện đủ bốn phiên | Gửi từ bản web sau bước kế tiếp, không gửi trong cửa sổ native |
| Treo tiến trình giữ phiên 116 giây bằng SIGSTOP, rồi SIGCONT | Còn đủ | Claude trả lời đúng |
| Cho máy ngủ thật từ 16:41:35 tới 17:17:28 | Còn đủ, trang không phải tải lại | Antigravity trả lời đúng |
| Cho máy ngủ lần hai từ 18:10:44 tới 18:14:52 | Còn đủ, PID không đổi | Claude đã trả lời xong một giây trước khi ngủ nên lượt này không chứng minh việc ngủ giữa câu trả lời |
| Thoát bản native lúc 18:44:11 khi Codex đang trả lời qua cầu nối | Codex viết xong lúc 18:44:30 khi không có Desk nào chạy; mở lại thì đọc được đủ 934 từ | Codex nhớ câu trước, trả lời đúng; gửi từ mẫu giao việc trong cửa sổ native |

Trong gần 36 phút ngủ đầu tiên, macOS tự thức hai lần, mỗi lần dưới 15 giây, nên quãng ngủ liền dài nhất khoảng 15 phút. Một shell in số thứ tự mỗi 5 giây chạy tiếp đúng số kế tiếp, không sót hay lặp.

### Ngủ khi agent đang trả lời

Thử trong cửa sổ native, mã của `62065604`, hai phiên tương tác mới, tiến trình giữ phiên do launchd khởi chạy như bản đóng gói. Mỗi agent được giao viết một truyện khoảng 2.500 từ, kết thúc bằng một dòng đánh dấu. Việc được dán bằng mẫu giao việc của Desk; công cụ trợ năng gửi ký tự Enter vào ô nhập của terminal, không phải phím bấm tay.

| Mốc | Claude Code, `haiku`, effort `low` | Codex CLI, `gpt-6-luna`, effort `low` |
|---|---|---|
| Nhận việc | 22:36:41 | 22:36:40 |
| Máy ngủ | 22:36:49, chưa trả lời xong | 22:36:49, chưa trả lời xong |
| Máy thức hẳn | 22:43:51 | 22:43:51 |
| Trả lời xong | 22:40:48, trong một lần macOS tự thức ngắn; 2.275 từ, đủ dòng đánh dấu | 22:45:04; 3.163 từ, đủ dòng đánh dấu |
| Hỏi lại về truyện vừa viết | Trả lời đúng | Trả lời đúng |

PID của Desk (76488), tiến trình giữ phiên (76894) và hai agent (78564, 79008) không đổi từ trước khi ngủ tới sau câu hỏi lại. Không phải nhập lại hay mở lại phiên. Máy cắm sạc và không tắt mạng bằng tay.

Lượt trước đó, máy ngủ từ 18:54 tới 22:11, không đạt. Các phiên còn nguyên PID tới 19:29:05, qua ba lần máy tự thức, rồi tiến trình giữ phiên và mọi agent kết thúc lúc 19:29:06. Lúc đó tiến trình giữ phiên do bản web khởi chạy từ shell của một phiên agent trong Orca. Nhật ký Orca ghi đóng phiên agent đó đúng giây này, và mã của Orca kết thúc mọi tiến trình mang nhãn của phiên, trừ ứng dụng mở qua LaunchServices. Không có bản ghi trực tiếp về tín hiệu đã gửi, nên đây là nguyên nhân suy ra từ nhật ký và mã. Hệ quả: `npm run web` do một agent khởi chạy có thể kết thúc cùng phiên của agent đó. Tiến trình giữ phiên của bản đóng gói thuộc launchd và đã kiểm là không mang nhãn này.

### Tiến trình giữ phiên bị treo khi Desk đang mở

Lượt thử trên làm lộ hai thiếu sót, sửa ngay sau đó:

- Trang hỏi danh sách phiên mỗi giây dù lượt trước chưa có trả lời, nên yêu cầu xếp chồng, và tab trống không nói lý do. Nay mỗi lúc chỉ có một lượt hỏi; sau 5 giây trang báo terminal và agent chưa trả lời. Treo lại 21 giây trên bản web, có tải lại trang giữa chừng: thông báo hiện ở cả hai lần, hết treo thì tự mất và hai phiên hiện lại.
- Mở bản native khi tiến trình giữ phiên đang treo thì cửa sổ hiện sau khoảng 18 giây, kèm lỗi "Resource temporarily unavailable". Nay lỗi nói đã chờ 15 giây và cần thoát FLOW rồi mở lại. Làm theo thì hai phiên hiện lại, cùng PID.

### Bản cũ và bản mới của tiến trình giữ phiên

Bản A mở phiên, bản B nhận lại, rồi A nhận lại và đóng. Cả 16 cặp giữ nguyên mã phiên, PID shell và PID tiến trình giữ phiên, đọc tiếp được đầu ra và gõ được. Đóng xong thì không còn shell hay socket.

| Bản | Giao thức | Giới hạn |
|---|---:|---|
| `d5910c4f` | 1 | Chưa có số lượt giữ, chưa có tin xác nhận mã thoát |
| `e97cba50` | 1 | Chưa có số lượt giữ |
| `e213a713` | 1 | Desk sau có thể phải đợi lượt đọc của Desk cũ |
| `c4f3efff`, cùng mã với `0b845825` | 1 | |

Bản 0.2.0 chưa có tiến trình giữ phiên nên không có phiên để nhận lại. Tiến trình giữ phiên không cấp số lượt giữ thì không chặn được yêu cầu trễ của Desk cũ; [ADR-0028](../decisions/ADR-0028-session-host.md#tương-thích-giữa-các-bản) có bảng khả năng từng bản. Ngày 2026-12-31 thử lại Desk hiện tại với tiến trình dựng từ `d5910c4f`, `e97cba50` và `e213a713`: cả ba giữ nguyên phiên và gõ được; hai bản đầu nhận yêu cầu trễ và được ghi đúng là không chặn, bản thứ ba từ chối. Test cố định dùng một cổng trung chuyển bỏ số lượt giữ thay cho binary cũ. Chưa có giao thức phiên bản 2 thật để thử. `mọi_tin_của_phiên_bản_1_phải_đọc_được_mãi` trong [định dạng tin](../../terminal/src/wire.rs), `mọi_yêu_cầu_mang_số_lượt_giữ_và_bản_cũ_không_cấp_số_thì_không_gửi` trong [phía Desk](../../terminal/src/client.rs) và bài kiểm từ chối phiên bản lạ trong [bài thử tiến trình giữ phiên](../../terminal/tests/host.rs) chạy trong CI.

### Chưa rõ và chưa thử

- Hai lần tab đang chọn đổi sang một phiên Codex khi không có thao tác thử nào. Người dùng cũng đang dùng máy, chưa lặp lại được và chưa rõ nguyên nhân.
- Phiên đã sống qua một đêm ngủ, xem [Ngủ qua đêm](#ngủ-qua-đêm-2026-12-31). Chưa thử đăng xuất.

## Ngân sách tài nguyên Desk

Bảng này ghi giới hạn đang có và phạm vi đo cho #365. Trần nội dung bản ghi và phân lượt đã được chốt như mục [đọc model từ bản ghi](#đọc-model-từ-bản-ghi-agent-2026-12-31). Áp lực PTY đã có số liệu ở mục [nhiều Desk tranh nhau](#nhiều-desk-tranh-nhau-tiến-trình-giữ-phiên-2026-12-30).

| Việc và bên giữ | Giới hạn hiện có và phạm vi cộng dồn | Khi bận hoặc vượt giới hạn | Bằng chứng còn cần |
|---|---|---|---|
| Dò và đọc model, [ModelSync](../../desk/src/agents/supervisor/running_model.rs) | 8 MiB nội dung bản ghi cho toàn bộ phiên trong một nhịp của một Desk. Tệp tên phiên trong luồng Claude đọc tối đa 64 KiB một tệp. Tối đa 1.280 mục duyệt và 1.280 kiểm tra đường dẫn bản ghi Claude mỗi Desk mỗi nhịp. | Phiên chưa đọc kịp hiện giá trị gần nhất chưa xác nhận. Bộ đọc ưu tiên phiên đã chờ. | Có số đo và ca vượt trần bên dưới. Codex và Antigravity không có trần; [số đo](#git-trên-nhiều-cây-cache-cấu-hình-và-tệp-đang-mở-2027-01-01) với 500 tiến trình là khoảng 1 ms mỗi nhịp. |
| PTY và kênh native, [Session Host client](../../terminal/src/client.rs), [bộ đệm Desk](../../desk/src/terminals.rs) | Tối đa 40 terminal một Host. Tối đa 512 KiB trang chưa hiện trước khi Desk dừng gửi cho terminal đó. Bộ đệm giữ tối đa 2 MiB cuối cho terminal. | Mở thêm Host khi cần. Trang báo số byte đã hiện để tiếp tục gửi. Phần đầu ra bị loại được đếm. | Số đo PTY và áp lực descriptor đã có. Mẫu năm fixture bên dưới chỉ đo bộ đọc model. |
| Cầu dev Web, [Server](../../web/src/server.rs), [Outbox](../../web/src/outbox.rs) | 64 kết nối đồng thời. Hộp đi của trang có trần 64 MiB cho tin kênh, 128 MiB tổng và tối đa 32 MiB một câu trả lời. Áp dụng cho dev Web trên loopback. | Kết nối quá giới hạn nhận lỗi 503. Hộp đầy ngắt trang và báo. Câu trả lời quá lớn trả lỗi kèm số byte. | Có ca trang đọc chậm và quá giới hạn. Kênh native có cơ chế xác nhận đầu ra riêng. |
| Hàng chờ khởi chạy, [LaunchQueue](../../desk/src/agents/launch_queue.rs) | Tối đa 64 lượt đang chuẩn bị hoặc chờ. Ngưỡng khởi chạy tới 8 lượt, trong đó ngưỡng model server tới 2. Hướng cấp lượt có xét áp lực và tuổi của yêu cầu. | Hết chỗ hoặc quá 30 giây chờ thì báo lỗi. Lượt bị hủy được lấy khỏi hàng chờ. | Có kiểm hàng chờ, hủy và cấp lượt. Chưa đo hàng chờ này cùng đường dò bản ghi. |
| Lệnh và I/O Git, [GitTurns](../../desk/src/git_turns.rs), [process](../../src/process.rs) | Một lượt ghi cho phạm vi cây, remote hoặc stash tương ứng, chờ tối đa 5 giây để lấy lượt. Git và gh có trần đầu ra 64 MiB cho mỗi lệnh. | Lượt bị chặn báo thao tác đang giữ chỗ. Vượt trần đầu ra dừng lệnh và báo nguyên nhân. | Có số đo 1, 4, 8 và 16 cây cùng sửa ở [Git trên nhiều cây](#git-trên-nhiều-cây-cache-cấu-hình-và-tệp-đang-mở-2027-01-01). Chưa đo repo lớn hoặc nhiều lệnh ghi cùng lúc. |
| Liệt kê tệp và cache cấu hình Git, [workspace](../../src/workspace.rs), [process](../../src/process.rs) | Danh sách workspace tối đa 20.000 tệp, đọc theo giới hạn loại tệp. Cache cấu hình Git giữ theo thư mục và dấu các tệp cấu hình được dùng, tối đa 1.024 thư mục. | Nêu hoặc đếm phần bị loại khỏi danh sách. Cache tải lại khi dấu cấu hình đổi. Đầy thì bỏ thư mục lâu không dùng nhất mà không lượt nào đang đọc; lần đọc sau của thư mục đó gọi lại hai lệnh Git. | Có số đo 200 repo và ca vượt trần ở [Git trên nhiều cây](#git-trên-nhiều-cây-cache-cấu-hình-và-tệp-đang-mở-2027-01-01). |

### Dò bản ghi Claude với năm phiên tổng hợp

Người dùng chốt hai trần dò theo REQ-055. Một vòng dò giữ tối đa năm con trỏ thư mục đồng thời. Mỗi phiên có tối đa 256 mục trong một lượt, tiến độ được giữ qua nhịp kế tiếp. Phiên ít được dò gần đây được xét trước. Mỗi phiên đã có bản ghi được chừa một phép kiểm trong trần, nên các phiên đang dò không làm nó mất xác nhận. Phiên rời danh sách, đổi định danh hoặc kết thúc dò thì giải phóng con trỏ. Điều kiện vượt tải thể hiện qua trạng thái chưa xác nhận. Lỗi duyệt mục được trả về và lượt sau thử lại. Các lần mở thư mục, kể cả thư mục rỗng, có trần riêng 1.280 lần mỗi nhịp. Thứ tự dùng ngân sách đọc nội dung giữ theo lượt đọc byte trước đó.

Bộ đếm tính mục do trình duyệt thư mục trả về và phép kiểm đường dẫn bản ghi. Việc đọc tệp nhận diện tiến trình, đọc nội dung và cơ chế dò của Codex/Antigravity có phạm vi riêng. Số descriptor lấy mẫu giữa các nhịp, không quan sát mức đỉnh bên trong lời gọi hệ thống.

Đo ba lần trên Apple M6, macOS 27.3 (26C62), Rust 1.100.1, cùng chế độ debug. Mốc trước thay đổi có mã chạy từ fd3e9e54cea6bec43cc4a4fb9304296a438b9b29 cùng fixture trong 0c31b62454b996d64cb93c31b56dfc92166066a5 và cùng phép đếm ListFDs ở bản sau. Trước mỗi ca dò, fixture mở và đóng một tệp đối chứng để kiểm bộ đếm. Bản sau đo đúng blob mã tệp `running_model.rs` `5d4adaa636d3a8369e03a91bcaf7d40a5fe1e933`. Biên dịch bằng `cargo test --locked -p flow-desk --lib --no-run --message-format=json`, rồi dùng `/usr/bin/time -l <binary> <tên ca đầy đủ> --ignored --exact --nocapture`. Hai ca là `đo_dò_bản_ghi_khi_năm_phiên_chưa_mở_log` và `đo_một_nhịp_khi_nhiều_phiên_cùng_tồn` trong module `agents::supervisor::running_model::tests`. Ca nội dung đặt `FLOW_MODEL_SESSIONS=5`. Chỉ dùng tệp dựng sẵn, không dùng nhà cung cấp.

| Chỉ số quan sát | Trước | Sau |
|---|---:|---:|
| Dò 256 thư mục, khoảng trung vị mỗi nhịp (ms) | 1,510–2,779 | 1,488–1,827 |
| Dò 256 thư mục, lớn nhất trong 96 nhịp (ms) | 12,679 | 6,163 |
| Dò, RSS cao nhất từng tiến trình | 11.534.336–11.550.720 byte | 11.173.888–11.288.576 byte |
| Dò, CPU user / system từng tiến trình | 0,01–0,02 / 0,08–0,14 s | 0,01 / 0,06–0,10 s |
| Dò, descriptor trước / đỉnh lấy mẫu / sau dọn | 3 / 3 / 3 | 3 / 8 / 3 |
| Đọc nội dung, khoảng trung vị mỗi nhịp (ms) | 260,362–516,368 | 239,897–252,845 |
| Đọc nội dung, lớn nhất trong các lượt đo (ms) | 705,111 | 294,893 |
| Đọc nội dung, RSS cao nhất từng tiến trình | 20.889.600–20.987.904 byte | 20.856.832–20.922.368 byte |
| Đọc nội dung, CPU user / system từng tiến trình | 1,28–1,48 / 0,02 s | 1,25–1,29 / 0,01 s |
| Đọc nội dung, descriptor trước / đỉnh lấy mẫu / sau | 3 / 3 / 3 | 3 / 3 / 3 |
| Dữ liệu tồn đầu ca nội dung và số nhịp đọc hết | 41.943.000 byte, 6 nhịp | 41.943.000 byte, 6 nhịp |

Dò không đọc byte nội dung. Cả hai bản đọc nhiều nhất 8.388.608 byte nội dung trong một nhịp. Các giá trị CPU và RSS tính cả chuẩn bị dữ liệu và bộ chạy test. Mẫu ngắn này chỉ mô tả hai fixture, chưa đo tích hợp Desk, PTY, WebKit, vòng đời thật hoặc ảnh hưởng tới nhà cung cấp.

## Git trên nhiều cây, cache cấu hình và tệp đang mở, 2027-01-01

Đo trên Apple M6, 32 GB, macOS 27.3, Rust 1.100.1, bản debug, máy rảnh, mã của `675f3090` cộng trần cache của thay đổi này. Chỉ dùng repo tạm và agent giả. Chạy lại và so với mốc bằng `node .github/scripts/desk_budget.mjs`. Mỗi ô ghi ba lượt theo thứ tự chạy.

Nhiều cây cùng sửa: mỗi agent giả có một worktree. Cứ 1,5 giây mỗi cây có thêm một tệp 200 dòng, đọc diff của từng cây, sáu vòng. CPU gồm Desk và mọi lệnh Git nó chạy, cả lệnh đọc diff. Độ trễ tính từ lúc ghi tệp xong tới lúc kênh theo dõi báo tệp đó. Số tệp mở là của tiến trình Desk, lấy mẫu mỗi vòng sau khi đọc diff nên có thể sót đỉnh ngắn.

| Cây | CPU mỗi lần sửa (ms) | CPU (% một nhân) | RSS (KiB) | Tệp mở, đỉnh lấy mẫu | Hiện thay đổi, p50 (ms) | p95 (ms) | Đọc diff, p50 (ms) |
|---:|---|---|---|---|---|---|---|
| 1 | 85 / 92 / 92 | 5 / 6 / 6 | 32192 / 32288 / 32400 | 6 / 6 / 6 | 532 / 507 / 510 | 1008 / 998 / 992 | 62 / 90 / 77 |
| 4 | 87 / 64 / 87 | 23 / 17 / 23 | 34032 / 33984 / 34144 | 8 / 8 / 8 | 515 / 499 / 506 | 929 / 993 / 958 | 63 / 58 / 65 |
| 8 | 84 / 72 / 67 | 45 / 38 / 36 | 38448 / 38672 / 38752 | 10 / 12 / 11 | 511 / 503 / 528 | 997 / 948 / 976 | 77 / 58 / 54 |
| 16 | 62 / 78 / 61 | 67 / 76 / 65 | 61728 / 63200 / 63088 | 14 / 15 / 15 | 519 / 505 / 517 | 937 / 962 / 988 | 56 / 61 / 56 |

CPU mỗi lần sửa không tăng theo số cây. RSS tính cả bộ chạy test và cộng dồn qua bốn mức trong cùng tiến trình.

Cache cấu hình Git: mở 200 repo nhỏ có cấu hình Git LFS, đọc lại, rồi xoá thư mục. Lần đọc đầu mất 2209 / 2177 / 2243 ms, đọc lại dưới 2 ms, RSS tăng 864 / 784 / 816 KiB. Xoá thư mục xong vẫn còn 200 mục: trước thay đổi này cache chỉ tăng. Nay có trần 1.024 thư mục. Thử trần 128 với 200 repo đọc lần lượt thì mọi lần đọc lại đều phải gọi Git, tổng khoảng 10 giây lúc máy bận, nên trần đặt cao hơn hẳn số cây thường mở.

Tệp đang mở của Codex và Antigravity: một phiên có nhiều tiến trình rảnh, tiến trình cuối mở 1.000 tệp, không tệp nào là bản ghi nên phải duyệt hết. 32 nhịp mỗi lượt.

| Tiến trình | Codex, trung vị (µs) | Codex, lâu nhất (µs) | Antigravity, trung vị (µs) | Antigravity, lâu nhất (µs) |
|---:|---|---|---|---|
| 1 | 1065 / 655 / 737 | 2234 / 729 / 980 | 734 / 671 / 746 | 928 / 916 / 1019 |
| 50 | 701 / 680 / 769 | 891 / 807 / 1054 | 683 / 692 / 770 | 872 / 762 / 1050 |
| 500 | 905 / 915 / 1086 | 1131 / 1281 / 1454 | 908 / 922 / 1048 | 954 / 940 / 1420 |

Khoảng 1 ms với 500 tiến trình là nhỏ so với nhịp một giây, nên không chia việc này ra nhiều nhịp như Claude. Lượt thăm dò trước đó, khi máy vừa dựng xong, có trung vị tới 4,3 ms và lần lâu nhất 74 ms.

Chưa đo: hàng chờ khởi chạy cùng lúc với đọc bản ghi, cache sau nhiều ngày, agent và bản dựng thật.
