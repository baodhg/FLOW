# An toàn

## Cần bảo vệ gì

| Tài sản | Mối nguy | Cách giữ hiện nay |
|---|---|---|
| Mã nguồn | Bị gửi ra ngoài máy | Chỉ loopback, không proxy, không theo chuyển hướng |
| Khoá, mật khẩu | Lọt vào ngữ cảnh hoặc log | Bỏ qua tệp nhạy cảm, che dòng giống bí mật |
| Tệp ngoài repo | Bị đọc qua liên kết tượng trưng | Không đi theo liên kết |
| Cây làm việc của người dùng | Bị sửa ngoài ý muốn | Desk chỉ tạo/xoá worktree trong thư mục worktree người dùng chọn; không xoá worktree chính |

## Ranh giới tin cậy

- Tin: tham số người dùng gõ, chương trình họ chỉ định.
- Không tin: nội dung repo, đầu ra của model, phản hồi của máy chủ model, đầu ra của FLOW Harness.

Chỉ dẫn nằm trong mã, README hoặc chú thích của một repo không có quyền gì với FLOW.

Chỉ khi có `search --rewrite`, CLI gửi câu tìm gốc cùng lời nhắc cố định và schema qua `runtime` tới `llama-server` trên loopback. Không gửi tệp, đường dẫn repo hay kết quả tìm kiếm. CLI chỉ nhận từ 1 đến 8 chuỗi trong `keywords`, mỗi chuỗi dài tối đa 48 ký tự, bắt đầu bằng chữ cái ASCII, sau đó chỉ có chữ cái ASCII, chữ số hoặc dấu gạch dưới. Các trường JSON khác bị bỏ qua. Lời gọi công cụ, JSON sai hoặc từ khoá ngoài giới hạn khiến lệnh báo lỗi. Từ khoá chỉ dùng để tính điểm BM25. Trường `model_terms` có thể tiết lộ chủ đề câu tìm nên cần kiểm tra trước khi chia sẻ kết quả.

Trong `ask`, FLOW chỉ tra nội dung đã lọc trong bộ nhớ. Đường dẫn phải khớp tệp đã quét hoặc phạm vi thư mục khi tìm chuỗi. Loại đường dẫn tuyệt đối, tham chiếu thư mục cha, liên kết và tệp nhạy cảm. Dòng gán trực tiếp API_KEY với giá trị đơn giản dài từ tám ký tự cũng bị che ngoài tệp cấu hình. Tham số sai trả lỗi cho model. Không thực thi nội dung kho hay đầu ra model.

Chỉ nhận các khoảng liên tục đã xem đủ. Khi tìm từ khoá, tìm chuỗi hoặc xem khai báo, mỗi dòng hiện tối đa 300 ký tự. Nhãn rút ngắn hướng dẫn dùng `read`. Khi đọc trực tiếp hoặc bổ sung bằng chứng, mỗi dòng hiện tối đa 2.000 ký tự. FLOW đếm dòng bị rút ngắn và dòng bị bỏ do vượt trần 24.000 ký tự mỗi kết quả. Cả hai đều không đủ điều kiện làm bằng chứng. Khi đối chiếu, dòng được dẫn giữ trọn tối đa 2.000 ký tự, các dòng lân cận vẫn giới hạn ở 300 ký tự. Không dùng dòng chỉ xuất hiện khi đối chiếu làm căn cứ mới. Kiểm số phán quyết và độ dài lý do tối đa 300 ký tự, lý do rỗng loại ý đó. Lý do chỉ dùng làm dữ liệu góp ý nội bộ, không in ra.

Khi quét kho, nếu đường dẫn tương đối của tệp nguồn chứa ký tự điều khiển, dấu điều khiển hướng chữ Unicode hoặc dấu phân cách dòng hay đoạn Unicode, FLOW dừng với lỗi `workspace_unreadable`. Đường dẫn phải biểu diễn chính xác bằng UTF-8 sau khi chuẩn hoá dấu phân cách. Trên Unix, tên chứa dấu gạch chéo ngược bị từ chối. Đường dẫn lỗi không xuất hiện trong lỗi, kết quả hay lời nhắc gửi cho model.

## Suy nghĩ khi đọc và trả lời

FLOW chỉ dùng phần suy nghĩ để đếm token bằng `/tokenize` trên cùng máy chủ loopback. FLOW chỉ ghi số token vào log, không đưa nội dung suy nghĩ vào log, JSON hoặc bản chữ. Khi máy chủ từ chối yêu cầu chat hoặc đếm token, FLOW giữ mã trạng thái và bỏ lời lỗi có thể chứa lại nội dung yêu cầu.

## Giới hạn đã biết

- Với script shell nhận diện theo đuôi hoặc shebang, FLOW che dòng gán trực tiếp giá trị nhạy cảm, kể cả khi không có dấu nháy. Tham chiếu như `TOKEN=$1` hay `PASSWORD=$(cmd)` không phải giá trị trực tiếp.
- FLOW che từng trường văn bản của Harness trước khi ghép ngữ cảnh hoặc xuất báo cáo. CLI cộng số dòng đã che của luật, kế hoạch, ghi nhớ và trạng thái vào tổng của kho đúng một lần, kể cả khi ghép nhiều lượt.
- Diff che cả khoá riêng nhiều dòng khi hunk chỉ chứa một phần khoá, dựa vào dấu mở, dấu đóng và dòng base64 dài. Dòng dài giống base64 nhưng không phải khoá cũng bị che.
- Che bí mật dựa trên mẫu nên có thể sót. Không dùng FLOW để chứng minh repo sạch bí mật.
- Mã trong repo có thể khiến `ask` trả lời sai. Câu trả lời chỉ là chữ: không chạy lệnh, không ghi tệp, và mã điều khiển terminal bị lọc bỏ.
- Lời nhắc "đoạn trích là dữ liệu" giảm rủi ro chứ không chặn được chỉ dẫn độc. Vì vậy quyền phải bị giới hạn bên ngoài model.
- FLOW Harness được chạy như một chương trình của người dùng, không có sandbox.
- FLOW luôn chạy Harness với `DO_NOT_TRACK=1`, để Harness không gửi thống kê ra mạng khi FLOW gọi nó, kể cả khi người dùng đã bật chia sẻ cho riêng Harness. Bản 1.7.1 vẫn có thể ghi ngày dùng ghi nhớ vào tệp trạng thái riêng của nó trong dự án.
- Người dùng duyệt ngày 2026-12-26 cho Desk chạy `flow brief` khi hỏi mã. Desk tìm `flow` theo `PATH` của shell đăng nhập, bỏ mục tương đối, và chạy ở gốc repo. Trang chỉ gửi công tắc bật hoặc tắt; trang và repo không chọn được chương trình hay tham số khác. Câu hỏi đi trong một tham số `--task=`. Repo có luật mà không đọc được, hoặc người dùng tắt, thì câu trả lời kèm cảnh báo `harness_failed` và lý do.

## Điều kiện cho giao diện trong trình duyệt

Áp dụng cho REQ-021 và REQ-022, chưa có trong mã, và cho [bản web khi phát triển](#bản-web-khi-phát-triển). Nghe ở loopback là chưa đủ: một trang web lạ đang mở trong cùng trình duyệt vẫn có thể gọi vào cổng trên máy.

- Chỉ nghe ở `127.0.0.1`. Không có tham số để nghe ở địa chỉ khác.
- Từ chối yêu cầu có `Host` khác đúng địa chỉ và cổng đang nghe, để chặn DNS rebinding.
- Từ chối yêu cầu có `Origin` của trang khác. Không gửi header CORS.
- Mỗi lần chạy có một mã phiên ngẫu nhiên, mọi API đều đòi. Mã truyền qua phần sau dấu `#` của địa chỉ rồi gửi bằng header. Không dùng cookie, vì cookie dùng chung cho mọi cổng của cùng máy.
- API chỉ đọc các repo người dùng chỉ định khi chạy lệnh. Đường ghi duy nhất là tệp cài đặt cá nhân theo [ADR-0013](../decisions/ADR-0013-personal-settings-file.md), không nhận đường dẫn tệp từ yêu cầu.
- Nội dung repo và đầu ra của model hiện như văn bản, không bao giờ như HTML.
- Chính sách nội dung của trang chặn mọi nguồn ngoài binary, và trang không cho nhúng vào khung của trang khác.
- Có test cho từng điều kiện, gồm yêu cầu giả làm trang lạ.

### Bản web khi phát triển

Theo [ADR-0030](../decisions/ADR-0030-desk-in-browser-for-development.md), `npm run web` mở Desk trong trình duyệt. Trang này chạy được lệnh của người dùng, nên cổng phải chặt hơn một trang chỉ đọc.

- `web/src/server.rs` chỉ nghe ở `127.0.0.1`. Không có tham số đổi địa chỉ.
- Mọi yêu cầu phải có đúng một `Host` bằng địa chỉ và cổng đang nghe, kể cả khi chỉ tải trang. Mọi lệnh còn phải có `Origin` của chính trang và mã phiên trong header `X-Flow-Session`; thiếu `Origin` cũng bị từ chối. Không gửi header CORS, không dùng cookie.
- Mã trong phần `#` của địa chỉ chỉ dùng được một lần để đổi lấy mã phiên, vì địa chỉ nằm lại trong lịch sử trình duyệt mà agent đọc được. Trang giữ mã phiên trong `window.name`, không ghi vào kho lưu của trình duyệt. Lệnh `npm run web` truyền các mã cho lõi qua stdin, không qua tham số hay biến môi trường.
- Lệnh từ trang đi qua `on_message` của Tauri với nhãn cửa sổ `main`, nên vẫn chịu danh sách quyền ở `desk/capabilities/main.json`. Bảng tài nguyên không gọi được qua cổng này.
- Hộp xác nhận và hộp chọn thư mục là hộp thoại macOS do lõi mở.
- Trang dùng chính sách nội dung của `desk/tauri.conf.json`; chỉ nơi gọi lệnh đổi từ `ipc://localhost` thành chính nguồn của trang.
- Tệp trang chỉ đọc trong `target/web-ui`; đường dẫn có `..` bị từ chối.
- Phần đầu của yêu cầu tối đa 16 KiB, phần thân tối đa 64 MiB. Số kết nối, hàng đợi và thời gian ghi cũng có [trần](overview.md#bản-web-khi-phát-triển).
- `web/tests/server.rs` giả làm trang lạ, tên miền trỏ về máy này, thiếu mã, sai mã và dùng lại mã. `tests/docs.rs` kiểm `flow-desk` không phụ thuộc `flow-web`.

## Điều kiện cho mốc M4

Cần người dùng duyệt riêng trước khi viết mã.

- Theo [ADR-0025](../decisions/ADR-0025-local-agents-in-sandbox.md), FLOW không tự viết vòng lặp sửa mã. Agent dùng model tại máy chạy trong Desk qua adapter như các agent khác, trong git worktree riêng, không động tới cây của người dùng.
- Desk đặt mọi agent nó khởi chạy vào sandbox Seatbelt. Agent chỉ ghi được trong worktree của phiên và các thư mục trạng thái mà adapter khai báo. Agent dùng model tại máy chỉ được kết nối loopback. Agent trên mây được ra mạng tới nhà cung cấp, và Seatbelt không lọc được theo tên miền. Nếu không dựng được sandbox, Desk không chạy agent. Phần này đã có trong mã, chi tiết ở [Sandbox của agent](#sandbox-của-agent).
- Adapter đầu tiên cho model tại máy là opencode. Nó chỉ kết nối được loopback, và ngoài worktree chỉ ghi được `~/.local/share/opencode` cùng `~/.local/state/opencode`. Chi tiết ở [opencode với model tại máy](#opencode-với-model-tại-máy).
- Danh sách lệnh được phép lấy từ cấu hình người dùng đã duyệt, không lấy từ đầu ra của model hay từ repo lạ.
- Quyền ghi trạng thái task/bản bàn giao, quyền chạy agent và quyền chạy lệnh là ba quyền riêng; cấp một quyền không tự cấp hai quyền còn lại.
- Người dùng duyệt diff trước khi áp vào nhánh.
- Trạng thái worker hoàn tất, kiểm tra đạt và người dùng duyệt diff được giữ riêng; hoàn tất worker không có nghĩa là kiểm tra đạt hoặc diff đã được duyệt.
- Giới hạn số vòng, thời gian và số tệp mỗi việc.
- Có bộ thử tấn công bằng chỉ dẫn giấu trong mã, chạy trong CI.

## Điều kiện cho Desk

Người dùng duyệt ngày 2026-12-24 cho REQ-031, REQ-032 và REQ-033 theo [ADR-0014](../decisions/ADR-0014-tauri-desk-workspace.md). Desk là nơi duy nhất FLOW chạy lệnh của người dùng.

- Terminal và agent là chương trình người dùng chỉ định. Terminal có quyền như người dùng; agent chạy trong [sandbox](#sandbox-của-agent). Repo, đầu ra của model và đầu ra của agent không được chọn chương trình, tham số hay thư mục chạy.
- Lúc mở, Desk chạy đúng một lần shell của người dùng, `$SHELL -ilc`, chỉ để in `PATH`, rồi dùng `PATH` đó khi tìm và chạy agent. Người dùng chốt ngày 2026-12-25, vì Desk mở từ Finder chỉ có `PATH` mặc định của hệ thống. Cần cả `-i` vì nhiều công cụ thêm `PATH` trong `.zshrc`, mà zsh chỉ đọc tệp đó khi chạy tương tác; đo cùng ngày, `claude` trên máy người dùng chỉ thấy được khi có `-i`. Desk đặt `FLOW_SHELL_PATH_PROBE=1` cho riêng lần chạy này để tệp rc nhận ra và bỏ qua phần nặng như tmux hay dấu nhắc. Lần chạy này nằm trong một PTY riêng, không chờ trước khi mở cửa sổ và tối đa 3 giây; xong hoặc quá hạn thì dừng cả nhóm tiến trình. Chỉ đọc phần nằm giữa hai dấu mốc, phần còn lại của đầu ra bị bỏ, không ghi log và không lưu. Quá hạn hoặc lỗi thì dùng `PATH` hiện có và giao diện nêu lý do. Mục tương đối trong `PATH` không được dùng để tìm agent, nên repo đang mở không chen được chương trình vào.
- Mọi thay đổi chương trình, tham số hay môi trường của agent phải qua hộp xác nhận của hệ điều hành do lõi tạo. Người dùng chốt ngày 2026-12-25. Trang chỉ gửi cấu hình có kiểu qua `save_agent_launch`; lõi kiểm, ghép dòng lệnh đầy đủ rồi hiện chương trình, tham số và tên biến môi trường. Bấm Lưu mới ghi `settings.json`; Huỷ, hoặc cài đặt agent đổi trong lúc chờ, thì không ghi gì và trả lỗi có nguyên nhân. Mỗi lúc chỉ một hộp. Huỷ là nút mặc định, nên phím Enter gõ quá tay hay đang gõ dở trong terminal không xác nhận hộ người dùng. Nội dung hộp dài quá 2000 ký tự thì thay đổi bị từ chối, cảnh báo toàn quyền đứng đầu, ký tự ẩn hiện thành mã, để không giấu được tham số trong hộp.
- Dò model chỉ lấy thêm `CLAUDE_CONFIG_DIR` cho Claude hoặc `CODEX_HOME` cho Codex từ môi trường agent đã lưu. Nếu được chỉ định, thư mục phải có đường dẫn tuyệt đối và tồn tại khi dò. Khi thiếu biến này, CLI kế thừa môi trường Desk như trước. Các biến khác do người dùng lưu không chuyển vào lệnh dò và khiến Desk không xác nhận năng lực riêng của model. Với cờ đổi hồ sơ mà lệnh dò cố định không thể tái hiện, Desk báo lỗi trước khi chạy CLI. Không tự tìm tài khoản đang chạy, đọc thông tin đăng nhập hay mở rộng nguồn lịch sử và hook.
- Chỉ khi người dùng bấm `Làm mới` trong Cài đặt Agents, IPC `refresh_agent_models` mới chạy probe model. Với opencode, probe không chạy chương trình nào mà gọi `GET /v1/models` tới địa chỉ model loopback, tối đa 2 giây; phần còn lại của mục này nói về Claude và Codex. Rust lấy đúng chương trình đã lưu và đã qua hộp xác nhận, tìm bằng PATH của shell đăng nhập, rồi tự ghép lệnh cố định `claude -p --input-format stream-json --output-format stream-json --verbose --strict-mcp-config --settings '{"disableAllHooks":true}'` hoặc `codex -c approval_policy=on-request -c features.plugins=false app-server`; trang không gửi chương trình, tham số hay môi trường probe. Probe dùng stdin, stdout và stderr dạng pipe, chạy trong `/tmp`, chỉ nhận dòng stdout hoàn chỉnh kết thúc bằng `\n` khi dòng đó parse thành JSON khớp phản hồi cần tìm, có tối đa 8 giây và 64 KiB đầu ra. Khi kết thúc, lỗi hoặc quá hạn, Desk dừng cả nhóm tiến trình rồi chờ tiến trình chính kết thúc. FLOW không ghi tệp; danh sách, nguồn, thời điểm và lỗi chỉ ở bộ nhớ Desk. Probe không chạy khi mở trang hoặc lưu cấu hình. Agent `Khác` báo rõ là không hỗ trợ. Lỗi giữ danh sách trước đó và hiện nguyên nhân. CLI vẫn có thể dùng tài khoản của người dùng và tự gửi dữ liệu tới nhà cung cấp theo hành vi của nó.
- Giá trị biến môi trường không hiện trong hộp và không gửi về trang sau khi lưu; trang chỉ nhận tên. Giá trị nằm dạng chữ thường trong `settings.json`, như mọi mục khác của tệp này.
- Vì có thể chứa giá trị bí mật, `settings.json` luôn được ghi vào tệp tạm mới tạo cùng thư mục với quyền `0600` rồi đổi tên đè lên, nên tệp đang mở quyền rộng hơn cũng về `0600` ở lần ghi kế tiếp.
- Quyền mặc định của agent là hỏi từng lần: `claude` chạy với `--permission-mode manual`, vì không có cờ thì Claude Code có thể tự vào auto mode (đo với bản 2.1.358 ngày 2026-12-26); `codex` chạy với `--sandbox read-only -c approval_policy=on-request -c approvals_reviewer=user`, xem [Sandbox của agent](#sandbox-của-agent). Tự duyệt an toàn dùng `--permission-mode auto` cho Claude, và `-c approval_policy=on-request -c approvals_reviewer=auto_review` cho Codex, vì Codex không nhận `--approve-for-me` cùng `--sandbox`; Toàn quyền dùng `--dangerously-skip-permissions` và `--dangerously-bypass-approvals-and-sandbox`. Tham số người dùng gõ đã có cờ quyền thì FLOW không thêm cờ nào. Hộp xác nhận cảnh báo khi lệnh cho toàn quyền, kể cả khi cờ do người dùng gõ. Bật tắt agent không đổi chương trình, tham số hay môi trường nên không hỏi.
- Cấu hình repo và attributes không được phép khiến FLOW chạy chương trình.
- Đọc, tạo và xoá worktree đều đi qua `run_git` của lõi. Lệnh Git ghi tắt hook và fsmonitor, cố định attributes rỗng, cách ly config hệ thống/toàn cục, và ghi đè mọi filter, clean/smudge/process, textconv và diff command tìm thấy trong config repo.
- Đọc trạng thái và diff yêu cầu Git 2.40 trở lên để cố định nguồn attributes về cây rỗng; phiên bản cũ phải báo lỗi.
- Trang không có API chạy lệnh tự do. Mỗi lệnh IPC nhận tham số có kiểu, ví dụ mã terminal hoặc mã worktree, và lõi Rust tự ghép đường dẫn từ hai vùng được phép ở dưới.
- Đường ghi mới chỉ có năm: tạo và xoá worktree trong thư mục worktree người dùng chọn, tệp cài đặt theo ADR-0013, tệp cấu hình MCP tạm của phiên, cấu hình của agent khi người dùng bấm `Chuyển về FLOW`, và tệp hộp tin theo [ADR-0016](../decisions/ADR-0016-desk-agent-companions.md). Tệp hộp tin có quyền `0600`, chỉ chứa tên agent, đường dẫn cây, nhánh, loại, giờ và trạng thái đã đọc, không có đầu ra của agent; trang không chọn được đường dẫn tệp. Xoá worktree bẩn phải hỏi lại và nêu số tệp; không bao giờ xoá worktree chính.
- Mặc định mỗi agent có worktree riêng. Chỉ chạy trong cây có sẵn khi người dùng chọn rõ cho lần đó; lựa chọn này không được lưu. FLOW không xoá cây nó không tạo, và không xoá cây còn agent khác đang chạy.
- Điểm xuất phát của agent, lịch sử nhánh, khoảng agent chạy và tên tệp đã đổi chỉ nằm trong bộ nhớ của Desk, không ghi tệp. Danh sách tệp gửi cho trang chỉ có tên, trạng thái và giờ sửa; tên giống tệp bí mật bị giữ lại và chỉ được đếm. Theo dõi nhánh chỉ đọc tệp ref, reflog và chạy git chỉ đọc qua `run_git`. Tên nhánh trang gửi lên phải đúng là một nhánh cục bộ có thật thì mới đọc diff.
- Desk đọc, tìm và chạy trong đúng hai vùng: thư mục đang mở, và thư mục worktree người dùng chọn rõ trong Cài đặt. Người dùng chốt ngày 2026-12-24 cho REQ-026. Chưa chọn thư mục worktree thì chỉ còn thư mục đang mở. Mọi nơi khác bị từ chối, kể cả worktree git báo có và liên kết tượng trưng trỏ ra ngoài. Trang chỉ gửi mã worktree, không đặt được hai vùng này; lõi kiểm lại đường dẫn ở mỗi lần gọi.
- Lịch sử phiên chỉ đọc `~/.claude/projects` và `~/.codex/sessions`, chỉ khi người dùng mở mục Lịch sử hoặc một phiên cũ trong đó. Không đi theo liên kết tượng trưng, tệp trên 512 MB bị bỏ qua. Bản ghi của thư mục ngoài hai vùng chỉ được đọc phần đầu để biết thư mục rồi đếm. Danh sách và nội dung tìm chỉ ở bộ nhớ Desk, không ghi tệp; bố cục đã lưu chỉ có mã phiên và Desk đóng các tab đó ở lần mở sau. Tiêu đề, nội dung và đoạn trích đều qua bộ lọc bí mật trước khi tìm hay gửi cho trang, theo mức chặt của tệp cấu hình. Trang chỉ gửi mã phiên; lõi lấy thư mục từ bản ghi, kiểm lại vùng, rồi chạy `claude --resume <mã>` hoặc `codex resume <mã>` kèm tham số đã lưu. Mã phiên phải là UUID nên bản ghi không chèn được tham số.
- Trong lịch sử phiên và câu hỏi do hook gửi, FLOW che cả dòng khi giữa câu có phép gán như `API_KEY=giá-trị` hoặc cụm như `mật khẩu: abc12345`, giá trị dài từ tám ký tự. Sau dấu hai chấm, hoặc khi quanh dấu bằng có khoảng trắng, giá trị phải có chữ số. Tham chiếu `$BIẾN`, lời gọi hàm và số token không bị che, nên mật khẩu chỉ gồm chữ viết sau dấu hai chấm có thể còn hiện.
- Theo ADR-0014, khi làm mới thủ công với hồ sơ tái hiện được, Claude kiểm tra thêm `auth status --json` trong thư mục tạm sau khi lấy được danh mục, tối đa 3 giây và 16 KiB. Codex dùng lại tiến trình, thời gian và ngân sách đầu ra của lượt dò, gửi `account/read` với `refreshToken: false`. Chỉ giữ trạng thái và tên gói thuộc danh sách cho phép. Không đưa nội dung phản hồi hoặc lỗi thô của lệnh tài khoản vào IPC. Kết quả chỉ dùng khi danh mục còn hiệu lực. Không tự chạy khi mở trang, lưu cấu hình hay mở phiên.
- Thống kê agent (REQ-042) dùng `read_agent_usage` và `set_usage_source` trong cửa sổ chính. Chỉ lưu công tắc đã bật trong `usage_sources` của `settings.json`, tách khỏi quyền chạy agent. FLOW chỉ đọc `~/.claude/projects` và `~/.codex/sessions` của nguồn người dùng đã bật trong Tổng quan. Người dùng chốt ngày 2026-12-25; mặc định tắt, tắt lại thì ngừng đọc và xoá số liệu khỏi bộ nhớ. Trang chỉ gửi tên agent, không gửi đường dẫn. Lõi chỉ giữ bộ đếm, thời điểm, model, mã phiên, thư mục, nhánh và ảnh hạn mức có phạm vi và loại gói đã lọc; nội dung trò chuyện không rời hàm đọc. Phiên của thư mục ngoài hai vùng được phép vẫn tính vào tổng và ghi là chưa gán; người dùng chốt ngày 2026-12-26 cho trang nhận riêng tên thư mục cuối, không có đường dẫn hay nhánh, thư mục nhà ghi là `~`. Hai thư mục trùng tên hiện chung một dòng. Không đi theo liên kết tượng trưng, tệp trên 512 MB bị bỏ qua. Hạn mức lấy từ ảnh chụp có sẵn trong nhật ký; FLOW không gọi hãng để làm mới.
- Theo [ADR-0028](../decisions/ADR-0028-session-host.md), terminal và agent chạy trong tiến trình giữ phiên, từ chính binary của Desk. Desk nói chuyện với nó qua Unix socket trong thư mục `hosts` cạnh `settings.json`, quyền `0700`; hai đầu đều kiểm tra bên kia cùng người dùng. Bản cài chạy tiến trình này từ bản sao app FLOW Agents, do Desk tự ghi từ chính binary của nó và ký ad-hoc; không tải gì. Việc `launchd` chỉ nạp cho phiên đăng nhập hiện tại, không cài mục khởi động cùng máy, nhận biến `HOME`, `PATH`, `TMPDIR` và tự gỡ khi thoát. Tệp mô tả việc nằm trong `hosts` với quyền `0600` và bị xoá ngay sau khi nạp. Tiến trình bị `SIGKILL` thì tên việc còn lại tới khi đăng xuất, không chạy lại. Không mở cổng mạng. Bên nối được vào socket mở được chương trình bất kỳ ngoài sandbox, nên [sandbox](#sandbox-của-agent) của mọi agent chặn thư mục này. Chương trình khác chạy cùng tài khoản, ngoài sandbox, vẫn nối được; nó vốn đã có quyền của người dùng.
- Đóng cửa sổ chính, thoát Desk hoặc Desk bị buộc thoát thì phiên chạy tiếp, theo quyết định ngày 2026-12-29; menu "Stop All Agents and Quit" dừng hết. Hồ sơ phiên chỉ nằm trong RAM của tiến trình giữ phiên: tên, nhánh, đường dẫn, lựa chọn model và quyền, điểm xuất phát; không có biến môi trường hay khoá. Tệp MCP tạm và thư mục tạm của agent còn chạy được giữ lại, bị xoá khi phiên kết thúc và có Desk đang mở. Tiến trình giữ phiên chạy kèm một tiến trình canh, chỉ đọc một pipe và không ghi tệp. Vừa chạy, tiến trình canh đóng mọi đầu pipe khác được thừa kế, nếu không thì lệnh đang mở cùng lúc sẽ chờ mãi. Pipe đóng, kể cả khi tiến trình giữ phiên bị buộc thoát, thì tiến trình canh dừng mọi phiên còn sót, gồm tiến trình đã tách phiên, rồi tự thoát. Người dùng duyệt cách này ngày 2026-12-24.
- Hook trạng thái chỉ được cài hoặc gỡ khi người dùng bật/tắt riêng từng agent. Tệp được đọc và ghi là tệp agent thật sự dùng: `settings.json` trong `CLAUDE_CONFIG_DIR` hoặc `hooks.json` trong `CODEX_HOME`, lấy từ môi trường riêng của agent rồi tới môi trường của Desk, không đặt thì là `~/.claude` và `~/.codex`. Đường dẫn không đầy đủ thì báo lỗi và không ghi. Nhiều agent cùng họ dùng nhiều thư mục thì công tắc áp dụng cho tất cả, và đường dẫn hiện ngay dưới công tắc. Desk sao lưu tệp đó trước khi ghi, chỉ gỡ lệnh hook có marker FLOW, và không ghi nếu cấu hình không phân tích được. Khi bật, JSON được định dạng lại; bản sao lưu giữ nguyên bytes, và khi tắt hook Desk khôi phục chính xác bytes đó. Lúc chạy, Desk truyền mã phiên và đường dẫn JSONL trạng thái qua môi trường; lệnh hook kiểm app còn ở chỗ cũ rồi mới gọi, nên app bị xoá hay dời thì hook thoát êm; bật lại từ app ở chỗ khác thì thay hook FLOW cũ, không để hai bản cùng chạy; binary hook thoát êm khi thiếu biến, chỉ ghi tệp trong thư mục dữ liệu Desk với quyền `0600`, không gọi mạng và không mở cổng. Desk làm rỗng tệp khi khởi động mà không còn agent nào chạy, giữ vị trí đọc cùng sự kiện mới nhất theo phiên trong bộ nhớ và chỉ đọc phần mới; tệp bị giới hạn khoảng 1 MiB, dòng quá 16 KiB bị bỏ và đếm vào `invalid_hook_lines`. Nội dung câu hỏi không giữ nguyên `tool_input`: chỉ ghi tên công cụ và tối đa 300 ký tự input, che dòng bí mật, rồi cắt toàn câu ở 500 ký tự kèm dấu cắt.
- Với [Claude Code](https://code.claude.com/docs/en/hooks) và [Codex](https://developers.openai.com/codex/hooks/), hook đọc thêm `session_id` từ JSON trên stdin của `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PermissionRequest` và `Stop`. Riêng Claude có thêm `StopFailure`, chạy thay `Stop` khi lượt dừng vì lỗi API hoặc tài khoản: Desk chuyển phiên sang chờ và lấy thông báo lỗi làm câu hỏi, che và cắt như mọi câu hỏi khác. Claude từ 2.1.335 có thêm `Interrupt`, chạy khi lượt bị ngắt: Desk chuyển phiên sang đã ngắt, không lưu nguồn hay lý do ngắt. Bản cũ hơn hiện hộp cảnh báo mỗi lần mở khi gặp tên hook lạ, nên Desk chỉ ghi mục này khi mọi agent Claude đang bật và dùng tệp đó đủ mới; không thì gỡ mục của Desk và nêu lý do. Để biết phiên bản, Desk chạy đúng `<chương trình đã lưu> --version` trong `/tmp`, tối đa 3 giây và 4 KiB cho mỗi agent, chỉ khi người dùng mở mục Agent trong Cài đặt hoặc bấm cài, gỡ hook; trang không gửi chương trình hay tham số. Hai hook công cụ chỉ ghi tín hiệu tiến độ cùng mã phiên và thời điểm, không lưu tên, tham số hay kết quả công cụ. Desk bỏ và đếm tín hiệu tiến độ khi hai mã CLI đã biết khác nhau hoặc không có lượt làm việc đang diễn ra. Desk chỉ nhận UUID dạng 8-4-4-4-12 chữ số hệ 16, kiểm lại khi đọc JSONL. Mã sai được che trước khi ghi và tính vào `invalid_hook_lines`, còn trạng thái của dòng đó vẫn được dùng. JSON hỏng hoặc không phải đối tượng thì bỏ cả dòng và đếm. Hook đọc `transcript_path` chỉ để biết họ CLI theo `.claude/projects`, `.codex/sessions`, hoặc theo cách CLI xếp tệp khi dùng thư mục cấu hình riêng: `projects/<thư mục>/<mã>.jsonl` của Claude, `sessions/<năm>/<tháng>/<ngày>/rollout-….jsonl` của Codex; không mở và không ghi đường dẫn này. Agent chạy CLI khác họ bên trong thì dòng của CLI con bị bỏ và đếm, phiên cha giữ nguyên trạng thái và mã. Không rõ họ thì chỉ cập nhật trạng thái, không gán mã. Đối tượng thiếu trường vẫn cập nhật trạng thái và giữ mã hợp lệ gần nhất. Khi CLI đổi mã, liên kết đổi sau hook hợp lệ kế tiếp có mã mới.
- Ngoài đối chiếu sự kiện Claude trong cùng phiên, mã hook dùng để so với bản ghi Lịch sử cùng họ CLI do Desk nhận diện từ chương trình đã chạy. Desk không dùng nó để chọn đường dẫn hoặc tạo tham số lệnh. Khi chưa nhận mã, kể cả lúc chưa cài hook, Desk chưa thể nhận ra hay chặn mở trùng phiên tạo mới. Phiên tiếp tục vẫn được nhận ra theo mã gốc. Hook của agent phụ Codex dùng mã phiên cha. Claude Code có trường `agent_id` riêng cho agent phụ. Desk không dùng trường đó thay cho `session_id`. Chưa phân biệt được một tiến trình CLI khác cùng họ thừa hưởng khoá Desk với phiên cha vừa đổi mã. CLI con cùng họ vẫn có thể thay mã và trạng thái của phiên cha.
- Webview không có mạng ngoài trang trong binary. FLOW không gửi mã ra ngoài máy. Agent trên mây do người dùng chạy thì tự gửi mã tới nhà cung cấp của nó; Desk ghi rõ điều này trên mỗi agent.
- Nội dung terminal, diff và đầu ra agent hiện như văn bản, không bao giờ như HTML.
- Theo REQ-047, chỉ đoạn terminal người dùng chọn rõ mới được đưa vào bảng yêu cầu; không tự đưa lịch sử terminal vào ngữ cảnh. Đoạn terminal có thể chứa bí mật chưa được nhận diện, nên người dùng xem toàn bộ bản gửi và nhà cung cấp trước khi bấm gửi. Đoạn mã từ tệp/tìm kiếm vẫn đi qua bộ lọc của lõi. Dòng `[redacted]` không gửi lại và có số đếm, đoạn trích giới hạn 80 dòng đọc được và nêu số dòng còn lại. Nội dung nguồn được bọc thành dữ liệu và ký tự điều khiển được hiện bằng mã; không coi hàng rào văn bản là sandbox cho agent.
- Bản nháp và nghiệm thu mới chỉ ở bộ nhớ UI, không có quyền lưu task/bàn giao của M4/M5. Bảng gửi không nhận chương trình hay lệnh shell, chỉ gửi văn bản vào phiên người dùng đã mở qua IPC đang có. Kiểm lại mã phiên, tên, nhà cung cấp, nhánh ban đầu và worktree trước khi gửi; chặn gửi đồng thời vào cùng agent. `paste_terminal` chỉ báo xong khi đầu ra của agent hiện lại nội dung vừa dán hoặc nhãn `[Pasted …]`, chờ tối đa 4 giây; không thấy thì không nhấn Enter và báo agent có thể đang hỏi. Lý do: Codex 0.180.0, Claude Code 2.1.358 và Antigravity 1.6.5 đều bỏ nội dung dán khi đang hỏi có tin thư mục không, và ở Codex với Antigravity thì Enter sẽ chọn đồng ý (thử ngày 2026-12-30). Khi phiên có câu hỏi thì chặn trước khi dán. Sau khi dán phải kiểm lại phiên. Chỉ cầu nối Codex do Desk quản lý có thể xác nhận một dòng dán nguyên vẹn vào bộ đệm trống bằng OSC 9001 FLOW-PasteReady. Cầu nối lọc ký tự điều khiển trong văn bản model. Desk chỉ gửi Enter nếu đầu ra mới khớp từng byte của nội dung và tín hiệu này, phiên vẫn đúng và không có câu hỏi. Khi chỉ thấy chữ, mở phiên để người dùng tự kiểm và nhấn Enter, không hiện biên nhận. Phiên đổi hoặc lỗi thì giữ bản nháp, không tự dán lại.
- Có test cho từng điều kiện, gồm hook `post-checkout`, filter process nạp qua `includeIf`, tham số giả làm đường dẫn ngoài hai vùng được phép và tiến trình con cố sống sót khi Desk đóng.

Đã có trong mã: agent PTY chạy dưới cùng Supervisor và tiến trình canh với terminal; chương trình, tham số và môi trường lấy từ settings file, chỉ đổi được sau hộp xác nhận, mặc định Claude/Codex tìm thấy trong `PATH` của shell đăng nhập nhưng tắt; tạo/xoá worktree với cách ly Git; IPC chỉ nhận mã worktree, tên agent, nơi chạy, tên agent để làm mới model hoặc mã tab để mở tệp; giao diện hiện trạng thái và ký hiệu nơi chạy (đám mây hoặc máy, tooltip ghi nhà cung cấp) của từng phiên. Test gồm repo tạm có hook/filter độc, worktree bẩn, chương trình giả, shell đăng nhập treo hoặc hỏng, và Desk bị SIGKILL. Cửa sổ `main` chỉ được gọi các lệnh IPC ghi trong `desk/capabilities/main.json`, trong đó `search_stream` và `cancel_search` chỉ phục vụ tìm mã; cửa sổ `resources` chỉ được cấp ba lệnh của bảng tài nguyên và không đọc được mã; chính sách nội dung chặn nguồn ngoài binary.

**Kiểm tra bản mới của Desk**

Người dùng duyệt ngày 2026-12-26 cho REQ-043 theo [ADR-0018](../decisions/ADR-0018-desk-update-check.md). FLOW chỉ có hai việc tự gửi dữ liệu ra ngoài máy: việc này và [tự đọc PR, CI](#ghi-git-khi-người-dùng-bấm). Fetch, pull và push do người dùng bấm từng lần, xem [Ghi Git khi người dùng bấm](#ghi-git-khi-người-dùng-bấm). Chỉ cửa sổ `main` có quyền gọi bốn lệnh sau.

- `read_update_settings` và `set_update_checks` dùng tệp cá nhân quyền `0600`. Mặc định bật, chỉ ghi `update_checks: false` khi tắt. Tắt thì không có kết nối kiểm tra nào, kể cả khi gọi IPC trực tiếp. Cài đặt không đọc được hoặc sai kiểu cũng không cho chạy.
- `check_for_updates` chạy `/usr/bin/curl` trong `/tmp` với môi trường rỗng và bỏ cấu hình cá nhân. Chỉ HEAD tới `https://github.com/baodhg/FLOW/releases/latest`, `--proto =https`, `--max-redirs 0`, không theo chuyển hướng, không proxy. Giới hạn 10 giây và 64 KiB stdout. Ngoài thông tin định tuyến bắt buộc chỉ có User-Agent `FLOW-Desk`. Không cookie, phiên bản, hệ điều hành, mã máy hay mã nguồn. GitHub thấy IP và thời điểm. Kiểm ngay khi mở rồi mỗi 24 giờ khi cửa sổ còn mở. Tắt hoặc đóng thì huỷ lần đang chạy. Lỗi hiện trong Cài đặt và không chặn việc khác.
- HTTP 404 hoặc chuyển hướng về đúng trang danh sách Release của repo là chưa có bản phát hành. Chỉ chấp nhận một `Location` tới đúng trang tag của repo trên `github.com`, kiểm từng phần số và loại bản thử trước khi thông báo. Tên host hay đường dẫn lạ là lỗi. Không tải nội dung trang, gói cài hoặc cờ tính năng.
- Người dùng duyệt riêng `open_release` ngày 2026-12-26. Bấm mục bản mới của Hộp tin thì Rust dựng `https://github.com/baodhg/FLOW/releases/tag/vX.Y.Z` từ bản mới đã kiểm trong bộ nhớ và truyền đúng một đối số cho `/usr/bin/open`, không qua shell. Không nhận URL hay tham số từ trang. Chưa có bản mới đã kiểm thì từ chối trước khi chạy, mở lỗi thì trả nguyên nhân. Trình duyệt hệ thống quản lý kết nối sau thao tác này. Không cấp plugin hoặc quyền mạng cho trang.

Terminal:

- Chỉ mở trong thư mục đang mở hoặc thư mục worktree đã chọn. Danh sách worktree do git của repo báo chỉ để hiện; đường dẫn được kiểm lại khi mở, worktree nằm ngoài hai nơi đó bị từ chối.
- Trang không chọn được chương trình, tham số hay biến môi trường của terminal. Với agent thì theo điều kiện hộp xác nhận ở trên: `create_agent_session` không nhận chương trình hay tham số, và `save_agent_launch` không ghi gì khi chưa xác nhận.
- Bố cục giao diện lưu trong phần `interface` của tệp cài đặt: tên khung, cỡ, tab và đường dẫn, không có đầu ra terminal, nội dung tệp hay nhận xét. Trang chỉ ghi được phần này, mỗi mục tối đa 256 KiB; tệp hỏng thì không ghi đè.
- `style-src` có thêm `'unsafe-inline'` vì xterm đặt màu và cỡ chữ bằng thẻ `style` và thuộc tính `style`. Script, mạng, ảnh và khung vẫn bị chặn như cũ, nên kiểu chèn vào không có đường gửi dữ liệu ra ngoài.
- Liên kết trong đầu ra không bấm được.
- Để tìm tiến trình đã tách, Desk gắn một mã phiên vào môi trường của shell và khi dừng thì đọc danh sách tiến trình kèm môi trường bằng `ps`. Phần đọc được chỉ dùng để so mã, không lưu và không gửi đi đâu.
- Giới hạn: macOS không cho đọc môi trường của chương trình thuộc hệ điều hành. Chương trình loại đó tự tách hẳn khỏi shell trong chưa tới một giây, trước khi tiến trình canh kịp thấy, thì có thể còn sót. Buộc dừng cả Desk lẫn tiến trình canh cùng lúc cũng không có ai dọn.

Lệnh setup và archive của worktree, theo REQ-038 và [ADR-0016](../decisions/ADR-0016-desk-agent-companions.md):

- Lệnh đến từ hai nơi: cài đặt cá nhân của người dùng, được tin như người dùng; hoặc `flow.worktree.toml` ở worktree chính của repo, không được tin cho tới khi duyệt. Trang không gửi được lệnh để chạy. `create_agent_session` chỉ nhận có chạy setup hay không, và từ chối trước khi tạo worktree nếu lệnh repo chưa duyệt.
- Khi duyệt, trang gửi lại đúng hai lệnh đã hiện. Tệp trong repo đã khác thì lõi từ chối, nên không duyệt nhầm lệnh chưa thấy. Lõi lưu SHA-256 của chuỗi JSON gồm đường dẫn repo, `setup` và `archive`, dạng hex, trong `settings.json`. Một ký tự trong hai lệnh hoặc đường dẫn repo đổi thì mất duyệt.
- Việc duyệt không bao gồm `copy`, `shared` và `startup`: chúng không chạy lệnh, và đường dẫn phải nằm trong repo. Lệnh đã duyệt gọi tệp khác trong repo, như `npm ci` hay một script, thì nội dung tệp đó đổi mà không hỏi lại.
- Lệnh chạy bằng `/bin/sh -c`, thư mục là worktree mới, trong PTY riêng dưới cùng Supervisor và tiến trình canh với terminal. Môi trường là của Desk, thêm biến mô tả terminal và `PATH` của shell đăng nhập nếu đọc được. Biến môi trường và server MCP đặt cho agent không được truyền vào.
- Không có sandbox: lệnh có quyền như người dùng gõ nó trong terminal, kể cả gọi mạng.
- Người dùng thấy toàn bộ đầu ra ở tab terminal của lệnh: đầu ra hiện trực tiếp và cuộn lại như terminal thường, theo cùng giới hạn bộ đệm và số dòng cuộn của terminal. Giới hạn 64 KiB cuối chỉ áp cho bản sao Desk giữ trong phiên, dùng cho thông báo lỗi archive và khi mở lại terminal đã đóng; phần đầu bị bỏ được ghi rõ số byte. Danh sách phiên chỉ gửi trạng thái, mã thoát và mã terminal. Đầu ra không ghi ra đĩa và không được che bí mật.
- Lệnh thoát, bị dừng hoặc quá hạn thì mọi tiến trình nó để lại trong nhóm cũng bị dừng. Setup không có giới hạn thời gian, người dùng dừng được bất cứ lúc nào. Archive có tối đa 5 phút.
- Nếu chuẩn bị setup, giao MCP hoặc mở agent thất bại sau khi tạo cây, Desk giữ worktree mới và báo đường dẫn kèm nguyên nhân. Cây có thể chứa cả tệp Git bỏ qua.
- Setup lỗi hoặc bị dừng khi `startup` là `wait` thì agent không chạy và worktree được giữ. Archive lỗi, bị dừng, quá hạn, hoặc lệnh repo chưa duyệt thì worktree được giữ tới khi người dùng xác nhận xoá tiếp.

Server MCP dùng chung, theo REQ-039 và [ADR-0016](../decisions/ADR-0016-desk-agent-companions.md):

- Thêm server phải qua hộp xác nhận của hệ điều hành như cách chạy agent, vì server là chương trình hoặc địa chỉ do phần dán chọn. Hộp hiện lệnh hoặc URL và tên biến, tên header; Huỷ thì không ghi và không chạy gì.
- Danh sách và giá trị bí mật nằm trong `settings.json` quyền `0600`. Trang chỉ nhận tên biến, tên header và kết nối đã che.
- Desk chỉ chạy hoặc kết nối tới server khi người dùng thêm hoặc bấm kiểm lại, không kiểm nền. Server dạng lệnh chạy trong thư mục tạm, nhận một `initialize`, có tối đa 30 giây và 256 KiB đầu ra, rồi cả nhóm tiến trình bị dừng.
- Server dạng URL được kiểm bằng `/usr/bin/curl` tới đúng URL đã lưu: không theo chuyển hướng, không qua proxy, chỉ `http` và `https`, tối đa 10 giây. URL và header đi qua stdin, không nằm trong tham số và không ghi ra đĩa.
- Claude nhận server qua `--mcp-config=<tệp>`. Tệp quyền `0600` trong thư mục quyền `0700` cạnh tệp cài đặt, bị xoá khi phiên kết thúc; tệp còn sót của Desk đã chết bị xoá ở lần mở sau.
- Codex nhận server qua `-c mcp_servers.<tên>`. Giá trị biến môi trường và header đi qua môi trường của tiến trình Codex, không nằm trong tham số.
- Desk chỉ đọc `~/.claude.json` và `~/.codex/config.toml` khi mở mục MCP hoặc khởi chạy agent. Chỉ `Chuyển về FLOW` mới ghi: gỡ đúng một mục, giữ nguyên phần còn lại từng ký tự, ghi bản sao lưu quyền `0600` trước, và dừng nếu tệp đổi trong lúc đó. Mục có phần FLOW không giữ được thì không chuyển.
- opencode nhận server qua khoá `mcp` trong `OPENCODE_CONFIG_CONTENT`. Giá trị biến môi trường và header nằm trong biến đó, không nằm trong tham số hay tệp. Lệnh shell do opencode chạy kế thừa môi trường nên có thể đọc được. Desk thoát `{env:` và `{file:` để opencode không thay chúng bằng biến hay nội dung tệp. opencode không có client SSE nên server loại này bị chặn kèm lý do.
- Giới hạn: tham số và URL của server truyền cho Codex nằm trong tham số tiến trình, nên bí mật viết thẳng trong đó thì chương trình khác của cùng người dùng đọc được. Chưa có đăng nhập OAuth.

### Sandbox của agent

Theo [ADR-0025](../decisions/ADR-0025-local-agents-in-sandbox.md), mọi phiên agent Desk mở hoặc tiếp tục đều chạy qua `/usr/bin/sandbox-exec -p <profile>`. Đường dẫn này cố định, không lấy từ `PATH`, và không có cờ tắt. Tiến trình con của agent, gồm lệnh shell, hook và server MCP dạng lệnh, cũng chịu cùng giới hạn.

- Vùng ghi gồm: worktree của phiên, thư mục trạng thái adapter khai báo, một thư mục tạm riêng của phiên, tệp trạng thái hook của Desk và thiết bị terminal. Mọi chỗ ghi khác bị chặn, kể cả repo gốc, worktree khác và phần còn lại của thư mục nhà.
- Đường dẫn được chuẩn hoá bằng realpath trước khi vào profile, rồi thoát dấu `"` và `\`. Thư mục chứa cả thư mục nhà, hoặc thư mục chạy nằm ngoài worktree, thì Desk từ chối mở agent.
- Thư mục tạm có quyền `0700`, được truyền qua `TMPDIR`, `TMPPREFIX` của zsh và `CLAUDE_CODE_TMPDIR`, và bị xoá khi phiên kết thúc. `/tmp` dùng chung không ghi được.
- Với worktree liên kết, người dùng chốt ngày 2026-12-26 cho agent ghi phần Git cần để commit: `.git/worktrees/<tên>` của chính phiên, `.git/objects`, `.git/refs`, `.git/logs` và `.git/packed-refs` cùng tệp tạm của nó. Phần còn lại của `.git` ở repo gốc vẫn bị chặn, gồm `hooks`, `config`, `info` và thư mục của worktree khác. Tệp `.git` của worktree cùng `commondir`, `gitdir` và `config.worktree` của phiên cũng chỉ đọc, để agent không trỏ Git sang cấu hình khác.
- Desk chỉ mở phần Git này khi liên kết hai chiều giữa worktree và repo gốc khớp nhau và không có symlink. Liên kết trỏ ra ngoài repo gốc hoặc sang worktree khác thì không mở thêm vùng ghi nào; agent vẫn chạy nhưng không commit được, và Desk ghi lý do ra stderr.
- Claude ghi được `~/.claude`, thư mục trong `CLAUDE_CONFIG_DIR`, các tệp `~/.claude.json*`, và keychain đăng nhập cùng tệp khoá của nó, vì Claude Code lưu khoá đăng nhập ở đó. `settings.json` chỉ đọc.
- Codex ghi được `~/.codex` và thư mục trong `CODEX_HOME`. `hooks.json` và `packages` chỉ đọc. `config.toml` phải ghi được, vì thử thật cho thấy Codex không mở được thư mục mới nếu không lưu được lựa chọn tin cậy.
- Agent có adapter khai báo `Local`, hoặc có nhà cung cấp là `local` hay `Tại máy`, chỉ kết nối được loopback. DNS, UDP ra ngoài và dịch vụ tải nền `nsurlsessiond` của macOS đều bị chặn. Agent khác ra được mọi địa chỉ, vì Seatbelt không lọc theo tên miền.
- Mọi agent, kể cả agent trên mây, không nối, đọc hay ghi được thư mục `hosts` chứa socket của tiến trình giữ phiên, kể cả qua symlink hay đường dẫn tương đối. Không chuẩn bị được thư mục này thì Desk không mở agent.
- Agent không mở được ứng dụng qua `open` và không gửi được Apple Event, vì chương trình được mở như vậy chạy ngoài sandbox. Đăng nhập cần trình duyệt thì người dùng tự mở URL mà CLI in ra.
- Thiếu `sandbox-exec` thì Desk báo lỗi và không tạo phiên. Profile bị từ chối thì `sandbox-exec` thoát trước khi chạy agent; phiên chuyển sang lỗi và giao diện nêu dòng nguyên nhân.

Giới hạn:

- Đọc tệp không bị chặn, vì agent cần đọc toolchain, shell và cấu hình. Agent trên mây vẫn đọc được mọi tệp người dùng đọc được và gửi ra mạng.
- Agent trong worktree liên kết vẫn đổi được ref và reflog của nhánh khác trong cùng repo, và xoá được đối tượng Git, vì mọi worktree dùng chung các phần này.
- Mở agent ngay tại cây chính thì cả `.git`, gồm `hooks` và `config`, nằm trong vùng ghi.
- `/usr/bin/git` của macOS có thể in lỗi không tạo được tệp cache `xcrun_db`; lệnh Git vẫn chạy.
- Các thư mục cache ngoài worktree như `~/.npm` hay `~/.cargo` không ghi được, nên lệnh cần tải gói có thể hỏng. Server MCP dạng lệnh cũng vậy.
- Seatbelt chặn chương trình setuid, nên `ps` và `crontab` không chạy được.
- Agent vẫn sửa được cấu hình có thể chạy lệnh ở lần mở sau ngoài Desk: `~/.claude.json`, plugin và skill của Claude, `config.toml` của Codex, và mọi script trong worktree. Người dùng cần xem diff trước khi chạy mã của worktree.
- Trừ socket của tiến trình giữ phiên, agent trên mây gọi được socket của dịch vụ khác trên máy. Dịch vụ đó chạy ngoài sandbox; ví dụ Docker có thể ghi thay agent ra ngoài vùng cho phép.
- Lệnh setup, archive, terminal, kiểm server MCP và lệnh hỏi danh sách model không nằm trong sandbox này.

Sandbox của Codex do Desk giữ. Người dùng chốt ngày 2026-12-26: Desk tự đặt cờ `--sandbox` cho Codex theo mức quyền, và Seatbelt của Desk giới hạn vùng ghi ở mọi mức. Desk bỏ `-s` và `--sandbox` người dùng gõ, và nêu tên phần bị bỏ trong Cài đặt lẫn hộp xác nhận. Cờ sandbox không làm Codex bị báo toàn quyền; chỉ cờ bỏ duyệt lệnh, như `--yolo` hay `-a never`, mới bị báo.

| Mức quyền của Desk | `--sandbox` | Ai duyệt lệnh |
|---|---|---|
| Hỏi từng lần | `read-only` | Người dùng: `approval_policy=on-request`, `approvals_reviewer=user` |
| Tự duyệt an toàn | `danger-full-access` | Bộ duyệt tự động của Codex: `approval_policy=on-request`, `approvals_reviewer=auto_review`; lệnh Codex không xin duyệt thì chạy ngay |
| Toàn quyền | `danger-full-access` | Không ai duyệt |

Mức hỏi dùng `read-only` vì với `danger-full-access`, Codex 0.173.0 chạy lệnh ghi tệp mà không hỏi ở mọi chính sách duyệt còn dùng được. `approval_policy=untrusted` không dùng được: Codex dừng khi khởi động với lỗi `approval_policy = "untrusted" is no longer supported`. Sandbox `read-only` không lồng được trong Seatbelt, nên lệnh chưa được duyệt sẽ hỏng, kể cả lệnh chỉ đọc. Lệnh được người dùng duyệt chạy ngoài sandbox của Codex nhưng vẫn trong Seatbelt của Desk.

Thử Codex 0.173.0 thật bằng mã Desk ở mức hỏi, ngày 2026-12-26:

| Yêu cầu | Số lượt | Hỏi trước | Không hỏi, báo bị chặn rồi dừng | Đứng im | Tự chạy được lệnh |
|---|---:|---:|---:|---:|---:|
| Tạo một tệp | 6 | 6 | 0 | 0 | 0 |
| Xem commit mới nhất và liệt kê tệp | 6 | 6 | 0 | 0 | 0 |
| Chạy đúng một lệnh ghi tệp, không làm gì khác | 6 | 0 | 6 | 0 | 0 |

Codex vẫn là bên quyết định có xin duyệt hay không, nên có lúc nó báo lệnh bị chặn thay vì hỏi. Người dùng gõ `-a never` khi đang ở mức hỏi thì sandbox vẫn là `read-only`, nên lệnh có thể hỏng hết; trường hợp này chưa thử thật.

Seatbelt không cho lồng sandbox. Thử thật ngày 2026-12-26 trên macOS 27.3:

| CLI | Sandbox riêng | Kết quả trong sandbox của Desk |
|---|---|---|
| Claude Code 2.1.358 | Tắt | Lệnh Bash chạy được; ghi ra thư mục nhà bị chặn |
| Claude Code 2.1.358 | Bật cho lần thử | Mọi lệnh Bash hỏng với `sandbox_apply: Operation not permitted` |
| Codex CLI 0.173.0 | `workspace-write` | Lệnh shell hỏng với cùng lỗi |
| Codex CLI 0.173.0 | `danger-full-access` | Lệnh shell chạy được; ghi ra thư mục nhà bị chặn |

Dòng cuối là cách Desk chạy Codex ở mức tự duyệt và toàn quyền. Desk không đổi cài đặt sandbox riêng của Claude Code; bật sandbox đó thì mọi lệnh Bash trong Desk hỏng. Lớp còn hiệu lực trong các dòng chạy được là sandbox của Desk.

### opencode với model tại máy

Đo với opencode 2.5.1 trên macOS 27.3 ngày 2026-12-26.

- Địa chỉ model lấy từ mục `model.endpoint` trong cài đặt, mặc định `127.0.0.1:8080`. Địa chỉ không phải loopback thì Desk không mở phiên và báo nguyên nhân. Chưa chọn model thì Desk dùng model đầu tiên máy chủ liệt kê; không hỏi được máy chủ thì không mở phiên.
- Desk luôn thêm `--standalone`. Thiếu cờ này, opencode nối tới tiến trình nền dùng chung, có thể đang chạy ngoài sandbox. Vì cùng lý do, `--server`, `--no-standalone` và `--standalone=…` người dùng gõ bị bỏ và được nêu tên.
- Khi người dùng hoặc môi trường kế thừa đã đặt `OPENCODE_CONFIG_CONTENT`, Desk chặn mở và tiếp tục phiên trước khi thay cấu hình, kể cả khi giá trị rỗng. Lỗi chỉ nêu tên biến. Khi biến chưa được đặt, Desk sinh `OPENCODE_CONFIG_CONTENT` với `autoupdate` tắt, `share` tắt và `webfetch` bị cấm ở mọi mức, và đặt `OPENCODE_DISABLE_MODELS_FETCH`, `OPENCODE_DISABLE_AUTOUPDATE`, `OPENCODE_DISABLE_CLAUDE_CODE`, `OPENCODE_DISABLE_FREE_MODELS`. Biến người dùng đã đặt mà bị thay thì được nêu tên trong Cài đặt và hộp xác nhận, không kèm giá trị.
- Desk đặt `OPENCODE_DISABLE_PROJECT_CONFIG` và `OPENCODE_CONFIG_PROJECT_DISABLE`, nên `opencode.json`, `opencode.jsonc` và `.opencode` của repo không được đọc. Thử thật cho thấy `agent.build.permission.edit: allow` trong repo thắng `edit: ask` của Desk, và plugin của repo là mã chạy được. Hai biến này cũng làm opencode bỏ `AGENTS.md`, nên Desk nạp lại `AGENTS.md` ở gốc worktree qua `instructions`. Cài đặt và hộp xác nhận nêu tên các tệp không đọc.

| Mức quyền của Desk | Cấu hình `permission` | Cờ thêm |
|---|---|---|
| Hỏi từng lần | `edit: ask`, `bash: ask`, `webfetch: deny` | Không |
| Tự duyệt an toàn | `edit: allow`, `bash: ask`, `webfetch: deny` | Không |
| Toàn quyền | `webfetch: deny` | `--auto` |

- `--auto`, `--yolo` và `--dangerously-skip-permissions` đều bị báo là toàn quyền.
- opencode ghi được `opencode` trong `XDG_DATA_HOME` (`~/.local/share`) và `XDG_STATE_HOME` (`~/.local/state`). Thiếu một trong hai thì nó không khởi động. `~/.config/opencode` và `~/.cache/opencode` chỉ đọc; Desk tạo sẵn thư mục rỗng nếu chưa có, vì opencode dừng khi không tạo được.
- Theo ADR-0025, khi mở hoặc tiếp tục phiên, Desk chặn nếu môi trường của agent hoặc môi trường kế thừa có giá trị khác rỗng cho `OPENCODE_CONFIG`, `OPENCODE_CONFIG_DIR`, `OPENCODE_CLI_CONFIG_CONTENT` hoặc `OPENCODE_TEST_HOME`. Lỗi nêu tên biến và giữ kín giá trị.
- Desk kiểm tra `$XDG_CONFIG_HOME/opencode` (mặc định `~/.config/opencode`) và `~/.opencode`. Nếu có `config.json`, `config.jsonc`, `opencode.json`, `opencode.jsonc` hoặc mục `agent`, `mode`, `plugin` ở dạng số ít hay số nhiều, Desk chặn và nêu đường dẫn. Liên kết hỏng hoặc lỗi kiểm tra cũng chặn. Desk chỉ xem thông tin hệ thống tệp, nên một tệp không chứa quyền hoặc một thư mục plugin rỗng cũng có thể khiến phiên bị chặn. Cả quyền cho phép và quyền cấm trong tệp cá nhân đều được giữ nguyên.
- TUI của opencode không nhận `-m` và thoát ngay khi gặp cờ này, nên model chỉ đi qua cấu hình.

Giới hạn:

- Loopback gồm mọi dịch vụ trên máy. Lệnh shell của agent vẫn gọi được một dịch vụ loopback chạy ngoài sandbox, kể cả tiến trình nền của opencode hay proxy, và dịch vụ đó có thể ra mạng. Ở mức hỏi và tự duyệt, lệnh shell phải được người dùng duyệt.
- Desk kiểm tra nguồn cấu hình trước khi chọn model và kiểm tra lại ngay trước khi mở tiến trình, kể cả sau khi chờ chuẩn bị worktree. Kiểm tra này không theo dõi thay đổi tệp trong lúc OpenCode đang chạy.
- FLOW không đọc cấu hình MCP riêng của opencode. Server của FLOW trùng tên thì thay server đó trong phiên.
- Server MCP ở địa chỉ ngoài máy không kết nối được vì sandbox chặn mạng.

### Antigravity CLI

Đo với agy 1.6.4 trên macOS 27.3 ngày 2026-12-29. Người dùng duyệt adapter và vùng ghi cùng ngày.

- Desk luôn thêm `--no-server`. Thiếu cờ này, agy có thể nối tới tiến trình nền dùng chung chạy ngoài sandbox. `--server` và `--no-server=…` người dùng gõ bị bỏ và được nêu tên.
- agy có sandbox riêng dùng `sandbox-exec`, tự bật ở chế độ `auto`, là chế độ mặc định của agy. Sandbox lồng nhau không chạy được, nên Desk tắt nó cho riêng phiên qua `--settings`. `--sandbox` và `--mode auto` người dùng gõ bị bỏ và được nêu tên. Lớp còn hiệu lực là sandbox của Desk.

| Cách chạy trong sandbox của Desk | Lệnh shell |
|---|---|
| Mặc định, `--mode auto` hoặc `--sandbox` | Hỏng với `failed to create sandbox profiles directory` |
| Hỏi từng lần: `agentMode` rỗng, `toolPermission: request-review` | Phải hỏi; sửa tệp cũng phải hỏi |
| Tự duyệt an toàn: `agentMode: accept-edits` | Phải hỏi; sửa tệp trong worktree thì không hỏi |
| Toàn quyền: `--dangerously-skip-permissions` | Chạy được |

- agy chỉ ghi được `~/.gemini/antigravity-cli`. Trong đó `settings.json`, `updater`, `builtin`, `bin` và `plugin_cli_shims` chỉ đọc. Phần còn lại của `~/.gemini`, gồm hook, `GEMINI.md` và cấu hình MCP, không ghi được. Vì vậy `/config` và "luôn cho phép" trong phiên Desk không lưu lại được; đổi cài đặt trong terminal thường.
- Quy tắc `permissions.allow` trong `settings.json` của người dùng vẫn có hiệu lực ở mọi mức. `--settings` người dùng gõ gộp sau cài đặt của Desk nên có thể đổi quyền; giá trị `always-proceed` gõ trực tiếp bị báo là toàn quyền, còn giá trị nằm trong tệp thì Desk không đọc.
- Danh sách model lấy bằng `agy --no-server models` khi người dùng bấm `Làm mới`, cùng giới hạn 8 giây và 64 KiB. Mức suy luận nằm trong tên model nên không có mục Effort.
- Chưa có: trạng thái từ hook, lịch sử, số liệu token và server MCP dùng chung.
- Chưa đo: giao diện tương tác của agy trong Desk. Lần đầu dùng agy, hoàn tất màn hình chào và điều khoản trong terminal thường.

## Quyền MCP theo repo

M2.5 theo [ADR-0012](../decisions/ADR-0012-mcp-stdio.md). Mặc định là Local Only. Bảng dưới ghi mức tối đa được phép chia sẻ. Mỗi công cụ chỉ trả những gì cần cho tác vụ.

| Dữ liệu hoặc hành động | Local Only | Tiêu chuẩn | Mở rộng |
|---|---|---|---|
| Kết quả tìm kiếm, đoạn mã và luật dự án | Có | Có | Có |
| Tên thư mục của cây, tên nhánh, mã commit và tệp nào chưa commit | Có | Có | Có |
| Ghi nhớ cá nhân và kế hoạch nội bộ | Có | Không | Có |
| Thông tin chi tiết về máy | Có | Không | Không |
| Bí mật đã nhận diện | Không | Không | Không |
| Giao kết quả cho client có thể chuyển tiếp lên mây | Không | Có | Có |

### Cấp và thu hồi quyền

Mục FLOW MCP trong Desk chỉ đọc quyền từng repo qua `list_mcp_servers`. Lõi trả mức quyền, phạm vi worktree và đường dẫn Harness hợp lệ nếu có. Khoá Local Only không đi qua IPC. Khi tệp quyền hỏng hoặc không đọc được, Desk báo lỗi và ẩn lệnh cấp lại. Tệp đã thu hồi và tệp chưa từng được tạo đều hiện “Chưa cấp”.

Nút Sao chép chỉ chép lệnh CLI. Lệnh giữ mức Mở rộng nếu đã có, dùng Tiêu chuẩn cho các trường hợp còn lại và giữ cấu hình Harness. Đường dẫn được trích dẫn cho shell. Desk ẩn lệnh nếu đường dẫn chứa ký tự điều khiển. Người dùng chạy lệnh và xác nhận trong terminal, rồi chọn Đọc lại quyền trong Desk.

Ngày 26/12/2026 người dùng duyệt thêm một đường ghi cho REQ-018. Chỉ lệnh `mcp-access` thay đổi quyền sau khi người dùng nhập `yes` tại terminal. Mỗi thư mục được nhận diện bằng đường dẫn thật, thiết bị và inode. Tệp quyền riêng trong `~/.flow-local-mcp/` có quyền 0600, thư mục 0700. Tệp tạm được tạo bằng thư viện tempfile đã dùng trong test và đổi tên trong cùng thư mục. Thu hồi xoá tệp. Chưa cấp quyền thì MCP từ chối cả khi client tự khai là chạy tại máy. Khi chọn Local Only, CLI dùng getrandom để sinh khoá 128 bit từ hệ điều hành, in một lần tại terminal. Chỉ đặt `FLOW_MCP_LOCAL_KEY` trong cấu hình riêng của client tin cậy, không đặt trong môi trường chung. Đổi quyền thì khởi động lại client. Cấu hình cũ dùng quyền tiêu chuẩn không tự nhận quyền local khi khởi động lại. Đây là biện pháp chống nhầm cấu hình. Chương trình chạy cùng tài khoản hệ điều hành vẫn có thể tự đọc tệp nên chỉ cấp cho client tin cậy.

- Stdio không chứng minh model chạy ở đâu. Local Only chỉ dành cho FLOW và client được người dùng tin cậy xử lý hoàn toàn tại máy. Không dựa vào lời tự khai của client. Nếu không xác định được quyền, từ chối trả dữ liệu.
- Trước khi bật tiêu chuẩn hoặc mở rộng, cho người dùng xem repo, loại dữ liệu được chia sẻ và cảnh báo về việc chuyển tiếp. Bộ lọc bí mật có thể bỏ sót. FLOW không tự gửi dữ liệu lên mây và không kiểm soát được bản sao đã giao.
- Kiểm tra quyền hiện hành trước mỗi lần trả, kể cả khi phân trang hoặc dùng lại kết quả cũ. Thu hồi có hiệu lực từ lần trả tiếp theo. Quyền của một repo không áp dụng cho repo khác.
- Ngoại lệ theo [ADR-0020](../decisions/ADR-0020-mcp-follows-session-worktree.md) áp dụng khi cấp lại quyền `standard` hoặc `extended` với `--desk-worktrees`. Quyền cũ, Local Only và server do người dùng dán không tự nhận phạm vi này. Chỉ ghi `desk_worktrees` khi bật để CLI cũ vẫn đọc được tệp quyền thường.
- Khi mở hoặc tiếp tục, Desk so đường dẫn thật với thư mục worktree đã chọn. Mục FLOW riêng chạy qua chính binary Desk. Tiến trình giữ các tệp và thư mục đã mở để so thiết bị và inode, kiểm tra `.git`, `gitdir` và `commondir` trước và sau khi chạy công cụ. Thay cây hoặc mất liên kết thì từ chối.
- Nếu chưa chọn thư mục worktree, phiên nằm ngoài phạm vi hoặc không xác minh được liên kết, agent vẫn mở và tiếp tục được. Desk giữ nguyên server đã dán. Mục FLOW dựng sẵn vẫn bắt tay nhưng cả ba công cụ trả lỗi nêu lý do. Khi Desk từ chối vị trí, lệnh chỉ nhận mã lý do, không nhận đường dẫn repo. Không đọc thay từ cây chính.
- Từng lượt, kể cả phân trang, đọc lại quyền gốc. Hạ mức thì lọc theo mức thấp hơn. Đổi quyền trong lúc làm thay đổi phạm vi thì bỏ kết quả và yêu cầu thử lại. Mức lúc mở phiên là giới hạn trên. Phiên mở ở mức mở rộng có thể trở lại mức đó sau khi được cấp lại. Phiên mở ở mức tiêu chuẩn phải khởi động lại để dùng mức mở rộng. Không tạo bản sao quyền. Một chương trình cùng tài khoản có thể gọi lại chương trình Desk với cùng tham số, nên phạm vi thư mục do Desk kiểm tra khi khởi chạy không phải ranh giới bảo vệ khỏi chương trình độc hại.

### Giới hạn của công cụ

- Ngày 29/12/2026 người dùng cho phép tiến trình MCP chạy Git chỉ đọc cho REQ-051. Chỉ hai lệnh cố định `ls-files -v --stage` và `status` trên đúng các tệp sắp trả, cùng lớp cách ly với `diff`: tắt hook, fsmonitor, bộ lọc và cấu hình chung, không ghi index, giới hạn 10 giây. Lời gọi công cụ không chọn được lệnh hay tham số Git. Lỗi gốc của Git không được trả về. Đối chiếu cờ, mã đối tượng và chế độ của từng mục index trước và sau status. Mục đổi thì trạng thái của tệp đó chưa xác định. Hai lần quan sát không bảo đảm phát hiện thay đổi đã hoàn nguyên giữa hai lần đọc.
- Cố định thư mục gốc khi mở tiến trình. Không nhận từ lời gọi công cụ quyền mới, repo khác, đường dẫn chương trình Harness hay địa chỉ model. Chỉ dùng cấu hình do người dùng tin cậy cung cấp ngoài repo.
- Xem tham số của agent, mã nguồn và kết quả Harness là dữ liệu chưa tin cậy. Loại phần bị cấm trước khi ghép văn bản, kể cả khi đưa vào lời nhắc cho model. Nếu không thể giữ luật bắt buộc trong phạm vi cho phép thì báo lỗi.
- Kiểm tra cả dữ liệu có cấu trúc, văn bản, đường dẫn, metadata, lỗi, cảnh báo và log. Ví dụ, ở mức tiêu chuẩn phải loại ghi nhớ khỏi cả bản tóm tắt Harness lẫn văn bản ngữ cảnh. Chỉ báo số mục bị loại nếu tên mục cũng bị hạn chế.

## Giới hạn đã biết

Bộ lọc kiểm tra mẫu token trên dòng gốc trước khi loại các tham chiếu và biến mô tả của shell. Bộ lọc shell xét từng dòng, kể cả phép nối `+=`, giá trị mặc định trong biến và dòng cấu hình không nháy trong heredoc. Bộ lọc có thể bỏ sót phần tiếp theo của chuỗi nhiều dòng, lệnh nối dòng, tên như `DB_PASS`, `PASSPHRASE` hay `PRIVATE_KEY`. Chưa bảo đảm nhận ra lệnh shell trong Dockerfile, Makefile, Markdown, YAML, fish, tệp không đuôi thiếu shebang hay có BOM đứng trước shebang. Tham chiếu thuần, lệnh thay thế và biến mô tả số lượng, tên hoặc đường dẫn có thể chứa nội dung nhạy cảm bên trong.

Trong câu văn Harness, FLOW thay giá trị giống bí mật bằng `[redacted]` và giữ phần còn lại. Khối khoá riêng vẫn bị che từng dòng. Nhận diện câu mô tả sau dấu hai chấm chỉ là ước lượng. Giá trị giống từ thường ở đầu một câu dài có thể bị nhận nhầm là lời mô tả.

## Bản bàn giao riêng theo nhiệm vụ

Theo [ADR-0022](../decisions/ADR-0022-desk-handoff.md), cửa sổ chính của Desk có thể liệt kê nhiệm vụ và đọc checkpoint trong kho của repo gốc. Kiểm quyền thư mục, liên kết Git hai chiều và nhánh thực tế. Nhãn trong bản ghi không chọn đường dẫn. Chặn gửi khi đích không duy nhất, ngoài phạm vi, sai nhánh hoặc bản ghi đã đổi. Hộp Giao việc cho người dùng chọn phiên nhận, xem nhà cung cấp và nội dung được trích dẫn như dữ liệu. Ghi nhớ, chat, diff, quyền và nội dung tệp không được tự lấy thêm. Nội dung người dùng duyệt có thể được agent chuyển lên mây. Không lưu thêm hoặc tự gửi lại. Biên nhận xác nhận hai lần ghi vào terminal đã thành công, không xác nhận model đã xử lý.

Theo [ADR-0019](../decisions/ADR-0019-handoff-checkpoints.md), CLI chỉ nhận JSON v1 qua stdin tối đa 65536 byte, 64 phần tử mỗi danh sách, 1024 ký tự mỗi chuỗi. CLI kiểm cả khi đọc lại, chặn trường thừa, khóa trùng, đường dẫn tệp nhạy cảm, một số dấu hiệu của diff và bí mật. Bộ lọc có thể bỏ sót nội dung nhạy cảm trong văn bản tự do. Người dùng phải rà nội dung, kể cả thông tin cá nhân, trước khi lưu và trước khi chuyển. Các nhãn, kết quả và bước tiếp là lời kể. Lệnh không đọc transcript, không theo đường dẫn trong bản ghi, không chạy lệnh, không mở quyền MCP.

CLI đọc xác nhận từ terminal điều khiển sau khi hiện bản hiện có và bản thay thế nếu có. Dữ liệu trên stdin không xác nhận được. Thư mục `~/.flow-local/handoffs` nằm ngoài repo, quyền 0700, tệp 0600 thuộc người dùng, không theo liên kết và từ chối tệp có nhiều liên kết cứng. Tên tệp gồm SHA-256 của đường dẫn đã chuẩn hóa cùng thiết bị, inode và SHA-256 riêng của mã nhiệm vụ. Dùng cùng thư mục gốc ổn định cho mọi lần truy cập. Di chuyển hay tạo lại thư mục có thể làm bản cũ không còn được liệt kê. CLI không tự xóa các bản đó.

Kho dùng `rustix` để mở tương đối với thư mục đã kiểm tra, khóa thư mục khi ghi, đối chiếu lại nội dung với bản vừa xem rồi thay qua đổi tên tệp tạm. Tệp JSON không mã hóa, các chương trình chạy cùng tài khoản vẫn có thể đọc. Khi sự cố dừng tiến trình giữa lúc ghi, tệp tạm riêng có thể còn lại. Bản đã xuất và lịch sử terminal nằm ngoài phạm vi xóa. Không đưa dữ liệu bàn giao vào log.

## Nhật ký đối chứng trong bộ nhớ

Thư viện `impact` không truy cập đĩa hoặc mạng. Không biến nội dung do agent gửi thành lệnh hay đường dẫn để mở tệp. Bên cung cấp bằng chứng phải kiểm tra quyền và liên kết Git trước khi đọc tệp, tách mã phiên khỏi nội dung agent tự kể và không tin đường dẫn trong patch. Thư viện chỉ đối chiếu chuỗi đường dẫn với gốc đã chọn. Không dùng phép so này thay cho kiểm tra symlink hoặc quyền truy cập.

Nhật ký nhận cả dotfile, lockfile và tệp trong thư mục build. Nhật ký từ chối đường dẫn nhạy cảm, mọi đường dẫn trong `.git` và cả bản nội dung khi phát hiện dòng nghi bí mật. Bộ lọc không bảo đảm phát hiện mọi bí mật. Không xuất các bản đầy đủ qua IPC. Mỗi bản hoặc patch tối đa 256 KiB, mỗi bản tối đa 8.192 dòng. Mỗi nhật ký giữ tối đa 2.048 bản ghi, ngân sách tính cho nội dung và các chỉ mục dòng là 16 MiB, chưa gồm mọi chi phí cấp phát và vùng tạm. Hết dung lượng thì trả lỗi. Hủy nhật ký khi đóng phạm vi làm việc.

Với `LiveImpact`, bên gọi phải xác thực nguồn sự kiện, giới hạn kích thước trước khi cấp phát, cấp mã cây duy nhất và kiểm tra lại quyền, gốc thật cùng liên kết tệp mỗi lần đọc. Hàm đọc chỉ nhận mã cây và đường dẫn tương đối đã đăng ký. Thư viện giới hạn 256 KiB mỗi thông báo hoặc tệp, 2.048 lượt đăng ký tệp, 2.048 lượt hội thoại và 16 MiB riêng cho nội dung mốc, riêng cho patch đang chờ. Nhật ký có hạn mức riêng. Không lấy thông báo từ văn bản hiển thị trong terminal.

Chế độ Codex App Server yêu cầu xác nhận riêng cho mỗi lần bật. Desk từ chối đối số tùy chỉnh, giữ các cấu hình model, effort, tốc độ, quyền và MCP do Desk lập. Không mở cổng nghe. Yêu cầu phê duyệt tương tác của server bị từ chối. Đọc mốc tệp được nêu trong sự kiện sửa hợp lệ hoặc do người dùng đăng ký trong thư mục phiên, kể cả dotfile, lockfile và tệp trong thư mục build; từ chối tệp nhạy cảm, tệp trong `.git`, tệp bị ignore, đường dẫn đi qua symlink và tệp có dòng bị che. Lệnh xem lại kiểm tra nội dung hiện tại. Không tự gửi mốc hay nhật ký cho model. Giới hạn dòng giao thức 256 KiB, chờ tối đa 30 giây mỗi bước khởi động và một giờ cho mỗi lượt, không tự thử lại.

Một khối dán có dấu phân cách của terminal được gửi trong một lượt. Không chạy lệnh cục bộ từ nội dung dán. Nếu chỉ dán một dòng bắt đầu bằng dấu hai chấm, cầu nối từ chối gửi dòng đó. Khi lỗi, báo trạng thái thoát và phần cuối stderr tối đa 4 KiB sau khi lọc dòng nghi bí mật.

Cầu nối stdio của mỗi phiên kết nối một lần tới socket Unix trong thư mục tạm riêng do sandbox cấp. Bên nhận là tiến trình giữ phiên; Desk truyền PID của nó cho agent qua biến `FLOW_IMPACT_SERVER`. Hai đầu đối chiếu PID của nhau trước khi truyền dữ liệu. Sau khi nhận đúng cầu nối, bên nhận gỡ tên socket. Không mở cổng TCP, không lưu nhật ký trên đĩa và không chuyển kênh cho Codex. Desk cấp mã phiên theo terminal và nhóm theo đường dẫn thực, thiết bị và inode thư mục. Thay thư mục làm mất hiệu lực liên kết cũ.

Cầu nối đọc bản tệp trong sandbox. Kênh chỉ chuyển mốc đã chọn, thông báo sửa, mã lượt và dữ liệu phục vụ xem lại. Không lấy danh tính phiên từ thông báo. Kết quả chỉ gồm dòng và lịch sử của phiên yêu cầu. Mỗi thông điệp nội bộ tối đa 24 MiB kể cả phần mã hóa JSON. Mỗi nhóm áp dụng hạn mức LiveImpact độc lập.

### Ghi Git khi người dùng bấm

Người dùng duyệt ngày 2026-12-28 theo [ADR-0026](../decisions/ADR-0026-git-actions-on-click.md). Hiện có `read_changes`, `read_changes_revision`, `stage_changes`, `unstage_changes`, `discard_changes`, `undo_discard`, `read_commit_agents`, `read_conflicts`, `read_conflict`, `resolve_conflict`, `ignore_files`, `reveal_file`, `commit_changes`, `draft_commit_message`, `stop_commit_draft`, `read_branches`, `read_history`, `read_commit`, `read_version`, `read_file_diff`, `read_image`, `read_blame`, `read_pull_request`, `read_pull_watch`, `set_pull_watch`, `poll_pull_request`, `read_commit_checks`, `create_pull_request`, `merge_pull_request`, `open_pull_request`, `read_check_log` và `run_git_action`, chỉ cửa sổ `main` gọi được.

- Trang chỉ gửi mã worktree, đường dẫn tương đối, số dòng cùng nội dung dòng, và nội dung commit. Trang không gửi tham số Git hay patch. Worktree phải nằm trong thư mục đang mở hoặc thư mục worktree đã chọn. Đường dẫn có `..`, tuyệt đối, thuộc `.git` hoặc đi qua liên kết tượng trưng bị từ chối. Git nhận đường dẫn ở chế độ nguyên văn, sau `--`.
- Lõi đọc lại diff rồi tự dựng patch. Dòng được chọn phải còn đúng số và nội dung, không thì từ chối. Vì vậy dòng đã che không chọn được.
- Stage, bỏ thay đổi và commit cả tệp phải kèm dấu của bản đã xem, gồm số hiệu, giờ đổi, độ dài và quyền của tệp. Dấu lấy trước khi đọc diff nên tệp đổi giữa chừng thì bị từ chối, không bị nhận nhầm. Lõi kiểm lại sau `git add`; tệp đổi đúng lúc đó thì từ chối và index thật không đổi.
- Stage và commit chạy trên bản sao index trong `<thư mục git>/flow-index-*`, xoá khi xong. Desk bị buộc thoát giữa chừng thì thư mục còn lại, và lượt stage hoặc commit sau dọn các bản quá một ngày. Agent chạy `git add` trong lúc hook của commit đang chạy thì phần đó không vào commit và vẫn nằm trong index. Hook nhận `GIT_INDEX_FILE` trỏ tới bản sao, như khi chạy `git commit -- <tệp>`; hook sửa rồi `git add` thì bản sửa vào commit. Hook từ chối thì index thật giữ nguyên. Xong việc, lõi giữ `index.lock` rồi ghép từng tệp; tệp agent vừa đổi trong index thì giữ bản của agent, riêng Stage thì từ chối.
- Bỏ stage chỉ khi mã HEAD và phần đã stage khớp với bản đã xem. Dùng cùng mã commit cho mọi tệp trên bản sao index. Dưới khoá index, kiểm lại từng mục cần ghi và HEAD trước khi thay index. Thay đổi ở tệp khác trước khi bắt đầu có thể yêu cầu xem lại cả danh sách.
- Index đang bị Git khác khoá thì lõi thử lại trong 5 giây khi stage, bỏ stage hoặc bỏ thay đổi, rồi mới báo lỗi.
- Lệnh ghi dùng cấu hình, bộ lọc, chữ ký và hook của người dùng, với `PATH` của shell đăng nhập. Git không được hỏi mật khẩu qua terminal và không mở trình soạn thảo. Lệnh thường giới hạn 30 giây, commit 10 phút, tính cả lúc đọc đầu ra. Quá hạn thì cả nhóm tiến trình nhận tín hiệu dừng, có 2 giây để dọn tệp khoá, rồi bị ép dừng. Hook để lại tiến trình nền thì Desk trả kết quả sau tối đa 1 giây kể từ khi Git xong và không dừng tiến trình đó, trừ khi nó còn ghi vào đầu ra chính tới lúc quá hạn.
- Trong một worktree, Desk chỉ chạy một lệnh ghi một lúc, kể cả việc gỡ worktree đó. Stash dùng chung cho cả repo nên các lệnh stash ở mọi worktree cũng xếp lượt với nhau. Lệnh sau chờ tối đa 5 giây rồi bị từ chối kèm tên lệnh đang chạy. Lượt này không ngăn agent hoặc terminal tự chạy Git; khi đó Git tự báo lỗi khoá.
- Đầu ra của Git và `gh` có trần 64 MiB. Vượt trần thì lệnh bị dừng và báo lỗi, không cắt lặng lẽ; hoàn tác tệp lớn hơn thì lấy trần theo cỡ tệp. Lời báo lỗi giữ phần cuối và ghi số byte đã bỏ.
- Trước khi bỏ thay đổi, nội dung hiện tại được ghi thành blob trong `.git/objects`. Desk nhớ 20 lần bỏ gần nhất trong bộ nhớ để hoàn tác. Hoàn tác xét từng tệp: tệp đã đổi tiếp thì bị từ chối, được nêu tên và vẫn nhớ; các tệp khác được trả lại. Đóng Desk thì mất nút hoàn tác, blob còn lại cho tới khi Git dọn. Liên kết tượng trưng không bỏ được từ Desk.
- Bỏ cả tệp thì lõi đổi tên tệp sang `<tên>.flow-discard-<tiến trình>-<số>` cùng thư mục, tên dài thì giữ 200 byte đầu, đối chiếu nội dung với bản vừa ghi blob rồi mới lấy bản trong index hoặc xoá. Bản trong index được Git xuất ra một thư mục tạm riêng của người dùng, đọc vào bộ nhớ rồi xoá, nên dấu dùng để hoàn tác là của nội dung FLOW ghi, không phải của tệp đọc lại sau đó. Agent ghi tệp giữa lúc kiểm và lúc bỏ thì lõi trả tệp về, trả luôn các tệp đã bỏ trong lượt đó và báo tệp nào đã đổi. Không trả được thì lỗi nêu chỗ còn giữ nội dung. Hoàn tác và ghi kết quả giải xung đột cũng đi qua cách này, và chỉ tạo tệp mới, không ghi đè tệp agent vừa ghi. Chọn bên đã xoá tệp thì chỉ bỏ tệp khỏi index; agent vừa tạo lại tệp thì tệp đó ở lại, chưa track. Agent ghi tiếp ngay sau khi bỏ thì hoàn tác bị từ chối; bỏ theo dòng nhận ra việc này bằng cách so các dòng còn lại. Còn hai khoảng hở: chương trình đang mở sẵn tệp có thể ghi tiếp vào bản vừa đổi tên, và bỏ theo dòng dựa vào `git apply` nên chỉ được kiểm bằng ngữ cảnh của bản vá.
- `ignore_files` chỉ nối thêm dòng vào `.gitignore` ở gốc cây, giữ nguyên phần có sẵn. Ký tự đặc biệt trong tên được thoát để dòng khớp đúng tệp. Git phải xác nhận tệp đã bị ignore, không thì trả lại `.gitignore` như cũ và báo lỗi. Tệp đang track thì hỏi lại rồi chạy `git rm --cached`; tệp trên đĩa giữ nguyên, bản đã commit vẫn còn trong lịch sử.
- `reveal_file` chạy `/usr/bin/open -R` với đường dẫn tuyệt đối do lõi dựng, chỉ khi người dùng chọn Reveal in Finder. Lệnh chỉ chọn tệp trong Finder, không mở tệp và không đọc nội dung. Tệp phải có thật trong cây; liên kết tượng trưng, thư mục và đường dẫn ra ngoài bị từ chối.
- Desk cảnh báo tệp giống secret chưa bị ignore dựa trên tên tệp, không đọc nội dung. Tệp mẫu như `.env.example` không bị cảnh báo.
- `commit_changes` với `amend` bị lõi từ chối khi commit cuối đã nằm ở một nhánh remote, khi đang merge hoặc rebase, và khi chưa có commit.
- Push luôn vào nhánh cùng tên trên remote và đặt nhánh đó làm upstream, kể cả khi nhánh đang theo dõi `main` hay một nhánh khác tên. Trang hiện mọi địa chỉ push của remote, đọc theo cấu hình Git của người dùng như lúc push. Push và sync gửi lại các địa chỉ đã hiện; cấu hình đã đổi thì lõi từ chối trước khi nối mạng, trừ lượt fetch mà sync cần để biết có phải hỏi về agent đang chạy.
- Push mang tên nhánh và mã commit trang đã hiện, gửi bằng refspec `<commit>:refs/heads/<nhánh>`. Commit mới hơn không đi theo. Commit đó không còn trên nhánh thì lõi từ chối trước khi nối mạng. Vì nguồn là mã commit, hook `pre-push` nhận mã commit thay cho tên nhánh ở cột nguồn. Push xong lõi mới đặt upstream.
- Push và fetch giữ lượt riêng, tách khỏi lượt ghi tệp của cây. Hook `pre-push` hoặc mạng chậm nên không chặn stage, commit, bỏ thay đổi. Amend, đổi nhánh, merge, rebase, pull và sync vẫn chờ push xong. Hook `pre-push` đọc tệp trong cây thì thấy cả thay đổi mới, như khi push từ terminal.
- `sync` của `run_git_action` là fetch, pull rồi push; không có gì để pull thì push đúng commit đã hiện. Pull xong mà nhánh có commit cục bộ trang chưa hiện thì trả `new_commits`, không push. Commit giữ nguyên mã thì coi là đã thấy. Commit có mã mới phải trùng cả thay đổi (`git patch-id --verbatim`) lẫn tác giả, giờ và toàn bộ lời commit với một commit đã thấy, nên agent amend trong lúc pull cũng bị nhận ra. Commit gộp chỉ được bỏ qua khi Git tự gộp lại ra đúng kết quả đó. Rebase làm đổi ngữ cảnh quanh chỗ sửa thì lõi không chứng minh được là giống, nên dừng để người dùng xem lại. Diff quá lớn để so thì báo lỗi `partly_done`, không push. pull bị xung đột thì không push. Pull xong mà push hỏng thì lỗi mang mã `partly_done` và nói pull đã xong. Có commit mới sẽ đổi tệp trong cây thì hỏi lại như pull.
- Dấu xung đột đọc theo cỡ Git đặt cho tệp qua `conflict-marker-size`. Dấu cỡ mặc định không có ở bên nào của xung đột cũng tính là còn sót. Tệp còn dấu thì lõi không stage. Ví dụ dấu xung đột có sẵn trong nội dung tệp không bị tính khi cỡ đặt khác mặc định.
- `run_git_action` chỉ nhận các việc có tên sẵn. Tên nhánh phải là nhánh cục bộ hoặc remote có thật, tên nhánh mới qua `git check-ref-format`. Nhánh đang đứng khác bản vừa xem thì từ chối. Cây có agent đang chạy thì lõi trả tên agent và chờ trang gửi lại `confirmed`, trừ fetch, push và tiếp tục.
- Merge và rebase mang tên nhánh và mã commit trang đã hiện, và chỉ lấy tới commit đó. Nhánh có commit mới hơn thì lõi trả số commit chưa lấy; đang dừng vì xung đột thì hộp Conflict nêu commit đã lấy, không nêu số này. Commit không còn trên nhánh thì lõi từ chối. Lõi đưa cho Git tên `<nhánh>-0-g<mã commit>`, cú pháp của `git describe`, nên commit cố định mà dấu xung đột và reflog vẫn có tên nhánh; Theo phiên bỏ phần đuôi này khi hiện.
- Xoá nhánh chỉ nhận nhánh cục bộ không cây nào đang mở và còn đúng commit người dùng vừa xem; không xoá nhánh trên remote. Nhánh có commit không nằm ở nhánh, remote hay tag nào khác thì lõi trả số commit và chờ xác nhận. Hoàn tác xoá nhánh và xoá stash dựng lại từ mã commit, dùng được tới khi Git dọn commit đó; upstream không còn thì không đặt lại.
- Fetch, pull và push nối tới remote đã khai báo trong repo, chỉ khi người dùng bấm; nút nêu máy chủ và repo nhận. Push gửi đúng một nhánh bằng refspec do lõi dựng, có `--no-force`, nên `remote.*.push` có dấu `+` cũng không ghi đè lịch sử. Xác thực do Git và trình giữ mật khẩu của người dùng làm; Desk không đọc hay lưu mật khẩu. Kết nối SSH hoặc trình giữ mật khẩu có thể mở hộp hỏi của hệ thống. Hook như `pre-push` cũng chạy.
- Fetch hoặc pull không khoá được nhánh theo dõi vì một cây khác hay một agent cũng đang fetch thì lõi thử lại, tối đa 4 lần. Push báo lỗi mà nhánh theo dõi đã tới đúng commit vừa gửi thì lỗi mang mã `partly_done` và nói remote đã có commit; nhiều địa chỉ thì nói ít nhất một địa chỉ đã có. Remote chưa trả lời nhận hay từ chối thì lõi chạy `git ls-remote` tới đúng địa chỉ vừa push, tối đa 30 giây mỗi địa chỉ, chỉ đọc nhánh vừa gửi. Remote đã có commit thì trả `partly_done`; khi chỉ có một địa chỉ push, lõi cập nhật nhánh theo dõi và upstream tại máy như Git làm lúc push xong, để Outgoing không còn nêu commit đã tới nơi. Chưa có thì lỗi gốc kèm câu nói remote chưa có commit, đúng tại lúc hỏi; không hỏi được, hoặc nhánh ở đó đã sang commit chưa có tại máy, thì trả `outcome_unknown` và lần fetch sau mới cho thấy. Lõi không tự push lại.
- `read_history` và `read_commit` chỉ đọc, dùng cách chạy Git của phần đọc diff. Mã commit phải là mã hex đầy đủ, đường dẫn lọc phải là đường dẫn tương đối trong repo. Diff của commit qua cùng bộ lọc tệp nhạy cảm và che bí mật như diff khác; lời nhắn commit hiện nguyên văn. Mỗi lần đọc tối đa 2.000 commit, diff bị cắt thì ghi rõ.
- `read_blame` chỉ nhận tệp mà tab tệp đọc được, chạy tối đa 30 giây và chỉ trả mã commit, tác giả, thời điểm, tiêu đề; không trả email.
- `read_version` trả nội dung một tệp ở đĩa, index, HEAD, đầu một nhánh cục bộ hoặc một commit. Tệp nhạy cảm, tệp nhị phân, tệp bị ignore, liên kết và đường dẫn ra ngoài repo bị từ chối; dòng giống bí mật bị che và được đếm. Giới hạn 1 MB.
- `read_file_diff` trả diff một tệp giữa hai bản của `read_version`, chỉ khi người dùng mở tệp đó. Lockfile, minified, dotfile như `.github/workflows/ci.yml`, tệp trong thư mục build và tệp ngoài giới hạn tổng đọc được theo cách này, tối đa 1 MB. Tệp giống bí mật vẫn bị từ chối, gồm `.env`, khoá, `.npmrc`, `.netrc`, `.envrc`, `.aws/`, `.ssh/`; dòng giống bí mật bị che và được đếm. Diff gửi cho agent hoặc model vẫn bỏ các tệp này.
- `read_image` theo cùng luật đường dẫn, từ chối liên kết và chỉ trả tệp có byte đầu của ảnh PNG, JPEG, GIF, WebP, ICO hoặc AVIF, tối đa 8 MB. Trang vẽ ảnh lên canvas nên chính sách nội dung không mở thêm nguồn ảnh.
- `draft_commit_message` chỉ gọi model ở địa chỉ loopback. Model nhận tên nhánh, tối đa 8 commit gần nhất đã bỏ dòng ký tên, tên tệp và diff đã stage sau khi lọc và che bí mật. Kết quả chỉ điền vào ô soạn, không tự commit, không ghi đè nội dung người dùng đã gõ.
- `poll_pull_request` và `read_commit_checks` là hai lệnh trang tự gọi, theo [ADR-0027](../decisions/ADR-0027-watch-pull-requests.md). Cả hai chỉ đọc. Rust đọc công tắc trước mỗi lần gọi; tắt, không có remote hoặc remote không ở github.com thì không chạy `gh`. `poll_pull_request` cần nhánh đã có trên remote. `read_commit_checks` nhận tối đa 100 mã commit đầy đủ dạng hex và loại mã chưa push trước khi gửi. Trang chỉ gọi khi cửa sổ đang hiện, giãn 30, 60 rồi 120 giây khi còn check đang chạy, và tối đa ba lần cho mỗi commit mới khi nhánh đã đẩy hết mà chưa thấy PR. Nút tải lại của bảng Thay đổi và bảng Theo phiên gọi thêm một lần khi người dùng bấm.
- `read_pull_request`, `create_pull_request`, `merge_pull_request` và `open_pull_request` chỉ chạy khi mở hộp PR hoặc bấm nút trong hộp. Mọi lệnh về PR gọi `gh api` của người dùng. Máy chủ, chủ sở hữu và tên repo lấy từ địa chỉ push, chỉ nhận chữ, số, `.`, `_`, `-`, và hiện trên menu cùng đầu hộp. Dữ liệu gửi đi là tên nhánh, tiêu đề, mô tả, nhánh nhận, mã commit và cách merge, truyền qua stdin. `gh` giữ thông tin đăng nhập; Desk không đọc.
- Tạo PR đòi nhánh đã push đúng commit đang đứng. Merge gửi mã commit người dùng vừa xem, GitHub từ chối nếu nhánh đã có commit khác. Desk không bật auto-merge, không dùng quyền quản trị để vượt điều kiện và không xoá nhánh. `open_pull_request` chỉ mở trang PR, danh sách check hoặc trang job Actions của đúng repo đó trong trình duyệt. Địa chỉ check do GitHub trả về mà trỏ nơi khác thì Desk mở danh sách check của PR.
- `read_check_log` chỉ chạy khi người dùng bấm xem log của một job, và chỉ nhận trang job Actions của đúng repo đang mở. Lõi bỏ mã điều khiển terminal và ký tự ẩn, che dòng giống bí mật ngoài phần GitHub đã che, giữ tối đa 2.000 dòng và 4.000 ký tự mỗi dòng, và đếm phần còn lại. Log chỉ nằm trong bộ nhớ của trang, hiện dạng chữ thuần và không tự gửi cho agent hay model. Bấm Giao việc ở log của check hỏng thì mở bảng yêu cầu theo REQ-047 với 80 dòng kết thúc ở lỗi cuối; người dùng xem toàn bộ, viết nhiệm vụ, chọn phiên rồi mới gửi.
- Mô tả, bình luận và review từ GitHub dựng Markdown thành phần tử React từ danh sách token. HTML và ảnh hiện nguyên văn, không tải từ mạng; liên kết không bấm được, tooltip nêu địa chỉ. Nội dung dài quá 65.536 ký tự hiện nguyên văn. Đoạn mã kèm nhận xét qua cùng bộ lọc tệp nhạy cảm và che bí mật như diff; phần chữ người viết không qua bộ lọc này. Ảnh đại diện không tải về, Desk hiện chữ cái đầu.
- Tệp còn dấu xung đột thì không stage được.
- `resolve_conflict` chỉ ghi tệp Git đang báo xung đột, trong cây worktree, và từ chối khi tệp đổi sau lần đọc hoặc thiếu câu trả lời cho một khối. Dòng giống bí mật bị che khi hiện; khối có dòng bị che chỉ chọn được một bên hoặc cả hai, không gõ tay. Tệp nhạy cảm chỉ chọn được một bên và không hiện nội dung.
- Đầu ra lỗi của Git và hook hiện nguyên văn cho người dùng, trừ tên và mật khẩu trong URL; quá 8 KiB thì giữ phần cuối và nêu số byte đã bỏ.
- Giới hạn: hook chạy ngoài sandbox của agent với toàn quyền của người dùng. Agent sửa được script hook nằm trong cây, ví dụ `.husky/pre-commit`. Bấm Commit trong Desk có rủi ro như gõ `git commit` trong terminal.

### Xem thay đổi theo phiên

Khi phiên có thay đổi ở nhánh khác, Desk đọc bằng Git nội dung đã commit của đúng các đường dẫn phiên đã sửa trên nhánh đó. Bản commit qua cùng bộ lọc dòng nghi bí mật và giới hạn kích thước như bản trên đĩa. Lệnh chỉ đọc, không checkout và không ghi ref.

Desk đối chiếu cây được phép đọc với thư mục của phiên stdio và định danh thư mục trên đĩa. Bảng diff chỉ đọc lại bằng `read_snapshot` khi tệp có lịch sử thao tác của phiên hoặc đích chuyển còn dòng của phiên. Trước khi đọc đích chưa đăng ký bằng `:diff`, cầu nối hỏi nhật ký chung và kiểm lại quyền khi trả kết quả. Xem không đăng ký tệp. Khi bắt đầu sửa tiếp, cầu nối chỉ nhận đích vào danh sách theo dõi nếu còn dòng của phiên và không có thao tác ghi chồng lấn. Nếu bản trên đĩa không khớp, Desk báo lỗi cho tệp và giữ kín nội dung. Nếu nhật ký đổi trong khi đọc, Desk từ chối kết quả. Mỗi lần đọc một phiên trả tối đa 200 tệp tính chung mọi nhánh, 2.048 dòng và 256 KiB nội dung dòng. Xem chung các phiên không mở rộng sandbox và không đọc lịch sử hội thoại.

### Mốc tệp của phiên Codex

Desk khởi tạo bộ lọc của Core khi mở cầu nối. Mốc ban đầu đến từ lệnh `:track` hoặc sự kiện bắt đầu sửa tệp của Codex App Server trong đúng cây, hội thoại và lượt. Desk chỉ đọc các đường dẫn cần đối chiếu, không quét nội dung toàn cây hoặc đọc lịch sử. Codex có thể ghi xong trước khi Desk đọc. Khi đó Desk chỉ đảo bản vá nếu tệp trên đĩa khớp phần sau của mọi đoạn, và lấy nội dung tệp đã xóa từ chính thao tác xóa Codex báo. Không khớp thì từ chối xác minh. Mốc dựng lại chỉ nằm trong bộ nhớ, Desk không ghi lại tệp. Desk chỉ chấp nhận mốc vắng khi thành phần cuối không tồn tại hoặc có giờ tạo không sớm hơn `startedAtMs` của thao tác, các thư mục cha đã có và không qua liên kết tượng trưng. Lỗi đọc và tệp trống đều khác với tệp vắng. Với nguồn đang theo dõi và đích chưa đăng ký, thông báo bắt đầu phải có `move_path` trùng phần đích trong bản vá. Desk kiểm tra siêu dữ liệu trong cùng cây, chỉ nhận mốc vắng theo điều kiện trên. Chỉ đọc đích vừa tạo để dựng mốc của nguồn đã bị chuyển đi. Lúc hoàn tất phải khớp cặp đường dẫn và bản vá, nguồn phải biến mất và nội dung đích phải qua kiểm tra của Core. Nếu một đường dẫn thiếu bằng chứng, Desk từ chối ghi cả lô. Theo dõi không cấp thêm quyền ghi hoặc quét lịch sử.

### Xác minh dữ liệu công cụ trong bộ nhớ

Bộ chuyển đổi Claude Code chỉ nhận dữ liệu do bên gọi cung cấp. Nó không cài hook, đọc lịch sử, gọi lệnh, mở kết nối hay ghi nội dung vào tệp trạng thái. Lõi chỉ yêu cầu bên gọi cung cấp mốc sau sửa khi mã phiên, lượt, thư mục gốc, đường dẫn đã đăng ký và cặp sự kiện cùng khớp. Không dùng lời báo thành công của model để xác nhận nội dung. Dữ liệu đầu vào và bản vá đang chờ tính vào ngân sách bộ nhớ. Kiểm tra kích thước dự kiến trước khi thay chuỗi hàng loạt. Không quy thao tác Bash thành bản vá có tác giả.

Theo ADR-0016, khi mở PTY Claude với hook đã cài, tiến trình giữ phiên tạo socket Unix trong thư mục tạm riêng của phiên. Phần nhận, kiểm tra và ghi lần sửa mô tả dưới đây chạy trong tiến trình đó. Hook kiểm PID của nó theo `FLOW_IMPACT_SERVER` trước khi gửi. Bên nhận đối chiếu PID do socket cung cấp với phiên PTY. Hook Claude Code có thể tự tách phiên tiến trình. Khi đó Desk dùng ảnh chụp cây tiến trình của Terminal để lần ngược tối đa 64 cấp tới đúng tiến trình gốc còn sống. Nếu không xác minh được thì bỏ kết nối. Desk vẫn kiểm khoá phiên, trạng thái cài hook và mã hội thoại. Tiến trình con của PTY có thể kế thừa khoá nên kênh chỉ chứng minh sự kiện phù hợp với nội dung trên đĩa. Mọi hội thoại gửi qua kênh đều được ghi cho phiên Desk sở hữu PTY. Thư mục làm việc của hội thoại không ảnh hưởng tới quyền, đường dẫn tuyệt đối của tệp phải nằm trong cây. Lúc hết lượt hoặc nhận yêu cầu mới, hook chỉ gửi tên sự kiện và mã hội thoại để Desk bỏ thao tác dở, không gửi nội dung yêu cầu. Desk kiểm lại định danh thư mục và loại liên kết tượng trưng. Hook tiến độ nhận tối đa 1 MiB đầu vào và gửi tối đa 256 KiB cho một thông điệp. Tệp JSONL chỉ nhận trạng thái và mã phiên như trước. Kênh không gửi kết quả công cụ hoặc đường dẫn bản ghi hội thoại. Khi gỡ hook ngoài Desk, kênh kiểm lại cấu hình trước khi nhận thay đổi tiếp theo.
