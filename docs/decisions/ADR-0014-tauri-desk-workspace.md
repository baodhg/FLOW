# ADR-0014: Desk dùng Tauri, mở mốc không gian làm việc song song M2

- Trạng thái: Đã thay thế một phần
- Thay bởi: [ADR-0028](ADR-0028-session-host.md) cho quy tắc mọi tiến trình con sống cùng cửa sổ chính; [ADR-0030](ADR-0030-desk-in-browser-for-development.md) cho quy tắc không mở cổng mạng, chỉ khi phát triển từ mã nguồn; phần còn lại vẫn áp dụng
- Ngày: 2026-12-24
- Yêu cầu: REQ-009, REQ-022, REQ-023, REQ-030, REQ-031, REQ-032, REQ-033, REQ-034

## Bối cảnh

Người dùng muốn FLOW có các tính năng tiêu biểu của Orca, mở mốc mới ngay và chạy song song với M2. Orca dùng Electron 45, không dùng Tauri. ADR-0010 đã chọn Tauri cho Desk nhưng chưa có số đo, và đặt mọi mã giao diện sau cổng M2.

Ngày 2026-12-24 đã dựng hai vỏ thử trong `/tmp`, cùng chạy trang mẫu giao diện FLOW, trên Apple M6 32 GB, macOS 27.3. Mỗi số là trung vị của ba lần đo. Khi đo, Docker, Orca và các phiên agent khác vẫn đang chạy.

| Số đo | Tauri 2.13 | Electron 45.8 |
|---|---:|---:|
| Dung lượng `.app` | 10,1 MiB | 253,4 MiB |
| Từ lúc mở tới khi trang tải xong | 268 ms | 333 ms |
| `footprint` lúc rảnh | 170,2 MiB | 202,9 MiB |
| `footprint` sau khi dùng | 168,2 MiB | 214,9 MiB |
| RSS lúc rảnh, cộng các tiến trình | 235,0 MiB | 455,1 MiB |
| CPU lúc rảnh | khoảng 0% | khoảng 0% |
| Phải tải thêm để dựng | không, dựng offline từ cache | khoảng 147 MiB |
| Bộ máy hiển thị | WebKit của macOS | Chromium 156 |

Electron hiển thị giống Chrome, sai khác rất nhỏ khi so ảnh. WebKit chạy được các tính năng CSS mà bộ giao diện dùng: `:has()`, `@starting-style`, `color-mix()`, `backdrop-filter`, `position: sticky` và Web Animations. Chưa so ảnh từng điểm ảnh giữa Tauri và Chrome. Chưa đo lần mở nguội có kiểm soát.

Phần lớn bộ nhớ của Orca không do Electron. Electron chiếm khoảng 253 trong 804 MB trên đĩa và khoảng 455 trong 1,6 GB RSS của phần vỏ. Phần còn lại là Node, Bun và các tiến trình phụ Orca tự chạy.

## Quyết định

- Desk dùng Tauri 2. Lõi Rust gọi thẳng từ vỏ, không có Node chạy cạnh lõi.
- Mở mốc W, chạy song song M2. Mã giao diện và mã Desk được viết trước khi M2 qua cổng. Phần cần hỏi đáp bằng model vẫn chờ M2.
- Chức năng chạy lệnh chỉ có trong Desk, gồm terminal, agent và worktree. Trang gọi lõi qua các lệnh IPC khai báo từng cái, không mở cổng mạng, nên không có bề mặt tấn công qua trình duyệt. Giao diện localhost giữ phạm vi chỉ đọc của ADR-0010.
- Một giao diện React dùng chung cho Desk và localhost. Thứ tự ở REQ-023 đổi: Desk được làm trước hoặc cùng lúc với localhost.
- Mọi tiến trình con sống cùng cửa sổ chính của Desk. Đóng cửa sổ đó thì terminal và agent con bị dừng. Riêng trên macOS, bộ đo tài nguyên của REQ-034 chạy tiếp trên thanh menu cho tới khi người dùng thoát Desk; người dùng chốt ngày 2026-12-24. Không có daemon, relay, SSH hay tài khoản. REQ-009 được hiểu là phiên Desk là một lệnh, kết thúc khi thoát Desk.
- Vỏ không bật plugin shell, filesystem hay HTTP của Tauri. Mỗi cửa sổ có capability riêng, chỉ gồm lệnh nó cần; bảng tài nguyên không gọi được lệnh đọc mã. Chính sách nội dung chặn mọi nguồn ngoài binary.
- Giao diện được kiểm trên cả WebKit và Chromium.
- Agent trên mây như Claude hay Codex được chạy trong Desk vì là chương trình người dùng tự chọn, như khi gõ trong terminal. FLOW không tự gửi mã nguồn ra ngoài máy. Mỗi agent mang ký hiệu cho biết nó gửi mã tới nhà cung cấp nào: đám mây cho agent trên mây, máy cho agent chạy tại máy; tooltip và nhãn đọc màn hình ghi đủ "Gửi mã tới <nhà cung cấp>" hoặc "Chạy tại máy". Ký hiệu có ở mọi nơi hiện agent, kể cả bảng chọn agent và đầu tab agent. Người dùng chốt ngày 2026-12-25; ngày 2026-12-26 người dùng bỏ nhãn chữ, chỉ giữ ký hiệu.

Đã cân nhắc Electron: giao diện hiện đồng nhất với Chrome, hệ sinh thái lớn và Orca đã chứng minh làm được. Đổi lại, app nặng gấp khoảng 25 lần trên đĩa, RSS gần gấp đôi, và phải chạy Node cạnh lõi Rust, trái hướng một binary của ADR-0002.

### Bổ sung ngày 2026-12-27

Người dùng duyệt chế độ Codex App Server qua stdio cho từng phiên mới khi chủ động chọn. Giữ PTY mặc định. Chế độ này không đọc nền lịch sử ở ADR-0016 và không cấp phép thêm lượt thử trên mây. Desk xác nhận bằng hộp thoại hệ điều hành trước khi tạo cây và dùng cùng sandbox, thư mục làm việc và cơ chế dừng tiến trình. Nếu không tương thích, báo lỗi để người dùng chọn lại.

### Tài khoản khi làm mới danh mục

Ngày 2026-12-27 người dùng duyệt cho Desk kiểm tra tài khoản khi bấm Làm mới của agent. Claude chạy thêm `claude auth status --json`. Codex dùng `account/read` với `refreshToken: false` trên cùng App Server. CLI có thể tự liên hệ nhà cung cấp. Desk chỉ giữ trạng thái và loại gói trong RAM cùng danh mục đúng hồ sơ. Không lưu email, mã tài khoản hay token đăng nhập. Không gọi API hạn mức. Quyền đọc ảnh chụp hạn mức trong nhật ký vẫn do từng công tắc của REQ-042 quyết định.

## Hệ quả

- ADR-0010 chuyển sang `Đã thay thế một phần`: phần localhost trước và giới hạn sau M2 không còn áp dụng cho Desk.
- Desk ghi tệp và chạy lệnh, nên mỗi phần phải đạt [điều kiện cho Desk](../architecture/security.md).
- FLOW không tự gửi dữ liệu ra ngoài máy, trừ kiểm tra bản mới của Desk theo [ADR-0018](ADR-0018-desk-update-check.md), đọc PR, CI theo [ADR-0027](ADR-0027-watch-pull-requests.md) và đo kết nối khi người dùng bật theo [ADR-0032](ADR-0032-measure-the-connection.md). Người dùng duyệt ngoại lệ thứ nhất và quyền mở trang phát hành khi bấm thông báo ngày 2026-12-26.
- Bản phát hành Desk cần ký và notarize. Chưa có trong quy trình.
- Mỗi thay đổi giao diện phải chạy được trên WebKit. Lỗi riêng của WebKit tìm bằng Web Inspector ở bản debug.
