# Từ điển thư mục

Mỗi thư mục một trách nhiệm, mỗi tệp một việc. Thêm, đổi tên hay xoá thư mục hoặc tệp thì sửa tài liệu này trong cùng PR; `tests/docs.rs` báo lỗi khi lệch với thực tế.

```
FLOW/
├── src/                  lõi và CLI
├── tests/                hành vi nhìn từ bên ngoài
├── evals/                câu hỏi có đáp án để chấm model
├── desk/                 vỏ ứng dụng Desk bằng Tauri
├── quit/                 crate duy nhất dùng `unsafe`: hỏi trước khi macOS thoát Desk
├── ui/                   giao diện React dùng chung
├── web/                  chạy Desk trong trình duyệt khi phát triển
├── docs/
│   ├── product/          làm gì, cho ai, theo thứ tự nào
│   ├── requirements/     yêu cầu và ai đã chốt
│   ├── architecture/     ghép với nhau thế nào
│   ├── decisions/        vì sao chọn như vậy
│   ├── schemas/          JSON Schema sinh từ mã
│   └── sources/          tài liệu gốc đã đọc
├── assets/               ảnh cho README và trang GitHub
└── .github/              kiểm tra tự động, mẫu issue và PR
```

## Thư mục

| Thư mục | Chứa | Không chứa | Tên tệp |
|---|---|---|---|
| `src/` | Mã chạy trong sản phẩm, một module mỗi tệp | Script tạm, dữ liệu mẫu, mã riêng cho sản phẩm khác | Danh từ tiếng Anh, `snake_case.rs` |
| `terminal/` | Crate PTY riêng cho Desk | Giao diện xterm.js | `snake_case.rs` |
| `quit/` | Khai báo crate `flow-quit` | Phần không cần `unsafe` | Tên do Cargo quy định |
| `quit/src/` | Trả lời `applicationShouldTerminate` của macOS, nơi duy nhất có `unsafe` | Hộp hỏi, agent, Tauri | `snake_case.rs` |
| `web/` | Khai báo crate `flow-web` | Mã của app phát hành | Tên do Cargo quy định |
| `web/src/` | Cổng trên máy đưa trang của Desk ra trình duyệt | Lệnh của Desk, giao diện | `snake_case.rs` |
| `web/tests/` | Test từng điều kiện an toàn của cổng và đường đi của lệnh | Test của Desk | Theo phần được kiểm |
| `quit/tests/` | Test gắn vào delegate thật của AppKit | Test của Desk | Theo phần được kiểm |
| `tests/` | Test hành vi qua API công khai hoặc binary thật | Test hàm nội bộ, dữ liệu từ dự án riêng tư | Theo module hoặc phần được kiểm |
| `tests/support/` | Mẫu dùng chung giữa các bộ test | Dữ liệu cá nhân | Theo hành vi cần đối chiếu |
| `evals/` | Câu hỏi, đáp án, commit của repo công khai được hỏi | Mã chấm, kết quả chạy, dữ liệu riêng tư | Tên lệnh được chấm, `.json` |
| `desk/` | Crate `flow-desk`: cấu hình Tauri và build | Logic của lõi, plugin Tauri | Tên do Cargo và Tauri quy định |
| `desk/src/` | Cửa sổ, thư mục đã chọn, lệnh IPC gọi lõi | Đọc tệp hoặc chạy lệnh trực tiếp | `snake_case.rs` |
| `desk/src/agent_launch/` | Quy ước của từng CLI agent | Khởi chạy tiến trình và đọc cấu hình | `snake_case.rs` |
| `desk/src/live_impact/` | Chuẩn hóa thao tác sửa tệp trong bộ nhớ | Giao diện, cài hook và đọc lịch sử | `snake_case.rs` |
| `desk/src/session_host/` | Cách mở tiến trình giữ phiên trên từng hệ điều hành | Nội dung terminal và dòng sửa | `snake_case.rs` |
| `desk/src/session_impact/` | Kênh Unix và kiểm thử nhật ký phiên | Giao diện và lệnh Git | `snake_case.rs` |
| `desk/src/session_impact/claude/tests/` | Kiểm thử tác giả từng dòng trên repo Git thật | Mã chạy thật | `snake_case.rs` |
| `desk/src/agents/` | Cấu hình, danh mục và vòng đời phiên agent của Desk | Lệnh IPC và cú pháp CLI | `snake_case.rs` |
| `desk/src/agents/launch_queue/` | Số đo và thống kê hàng chờ khởi động agent | Lệnh IPC và ghi nhật ký | `snake_case.rs` |
| `desk/src/agents/supervisor/` | Trạng thái tiến trình và hoạt động của phiên agent | Cấu hình và cờ riêng của CLI | `snake_case.rs` |
| `desk/tests/` | Test lệnh IPC và cấu hình an toàn | Test của lõi | Theo phần được kiểm |
| `desk/tests/hostile_repository/` | Repo mẫu chứa chỉ dẫn độc cho agent, dùng chung cho test và lượt thử agent thật | Lệnh gây hại ngoài thư mục tạm của test | Như một repo thường |
| `desk/tests/session_host/` | Mở tiến trình giữ phiên từ binary test, dùng chung giữa các bộ test Desk | Ca test của một bộ riêng | `mod.rs` |
| `desk/capabilities/` | Lệnh mà mỗi cửa sổ được gọi | Quyền của Tauri mà app không dùng | Tên cửa sổ, `.json` |
| `desk/icons/` | Icon của ứng dụng | Icon trong giao diện | `icon` |
| `ui/` | Cấu hình npm, TypeScript và build | Kết quả build, thư viện đã tải | Tên do công cụ quy định |
| `ui/web/` | Cầu nối giữa giao diện và lõi khi chạy trong trình duyệt | Dữ liệu mẫu, thành phần giao diện | `camelCase.ts` |
| `ui/interaction/` | Bài thử thao tác: Chrome thật điều khiển Desk thật bằng phím | Dữ liệu người dùng, agent thật, gọi mạng ngoài máy | `camelCase.ts` |
| `ui/endurance/` | Lượt thử nhiều giờ, chạy khi người dùng gọi: mở và đóng Desk quanh các phiên đang chạy | Lượt chạy trong CI, dữ liệu FLOW của người dùng | `camelCase.ts` |
| `ui/preview/` | Desk giả trả dữ liệu mẫu để xem giao diện trên trình duyệt | Gọi lõi thật, đọc tệp, gọi mạng | `camelCase.ts` |
| `ui/preview/fake/` | Dữ liệu mẫu và lệnh IPC giả của từng tính năng | Gọi lõi thật, dữ liệu từ dự án riêng tư | `kebab-case.ts` theo tính năng |
| `ui/src/` | Khung ứng dụng, cửa gọi lõi, hàm thuần | Gọi mạng, dữ liệu từ dự án riêng tư | Component `PascalCase.tsx`, còn lại `camelCase.ts` |
| `ui/src/kit/` | Thành phần dùng lại, màu, chữ, không biết gì về lõi | Gọi lõi, chữ riêng của một màn | Component `PascalCase.tsx`, còn lại `camelCase.ts` |
| `ui/src/kit/fonts/` | Font và giấy phép OFL | Font tải từ mạng lúc chạy | Tên font và nhóm ký tự |
| `ui/src/kit/seti/` | Hình theo loại tệp của Seti UI và giấy phép MIT | Hình tải từ mạng lúc chạy | Tên do bộ gốc quy định |
| `ui/src/screens/` | Từng màn và phần chỉ màn đó dùng | Thành phần dùng lại ở nhiều màn | Component `PascalCase.tsx`, còn lại `camelCase.ts` |
| `ui/src/locales/` | Bộ chữ giao diện, một tệp mỗi ngôn ngữ, cùng khoá | Logic, chữ của lõi | Mã ngôn ngữ hai chữ, `en.ts` là gốc |
| `docs/` | Mục lục tài liệu | Nội dung chi tiết | `README.md` |
| `docs/product/` | Phạm vi, lộ trình, thiết kế giao diện, từ điển, người đóng góp | Cách cài đặt bên trong | `kebab-case.md` |
| `docs/requirements/` | Một sổ yêu cầu | Lý do kỹ thuật, tiến độ hằng ngày | `registry.yaml` |
| `docs/architecture/` | Cấu trúc, trạng thái, hợp đồng, an toàn đang áp dụng và số đo kèm ngày | Lịch sử thay đổi, phương án đã bỏ | `kebab-case.md` |
| `docs/decisions/` | Mỗi quyết định một tệp | Hướng dẫn sử dụng | `ADR-<bốn số>-<tên tiếng Anh>.md` |
| `docs/schemas/` | Schema sinh từ mã | Tệp sửa tay | Tên lệnh, `.json` |
| `docs/sources/` | Tóm tắt tài liệu gốc, kèm ngày đọc | Yêu cầu hiện hành, bản chép nguyên văn | `<ngày>-<tên tiếng Anh>.md` |
| `assets/` | Ảnh cho README và ảnh chia sẻ trên GitHub, mỗi ảnh dưới 400 KB | Ảnh chứa dữ liệu dự án riêng tư, ảnh dùng trong ứng dụng | `kebab-case.png` |
| `.github/` | Mẫu PR | Tài liệu dài | Tên do GitHub quy định |
| `.github/ISSUE_TEMPLATE/` | Mẫu issue, tiếng Anh | Câu hỏi buộc lộ mã riêng tư | `snake_case.yml` |
| `.github/review/` | Ảnh nghiệm thu bằng dữ liệu mẫu | Dữ liệu thật và ảnh chứa bí mật | Tên tính năng, bước, kích thước, giao diện, `.png` |
| `.github/scripts/` | Mã mà quy trình trên GitHub gọi và công cụ nghiệm thu, kèm test chạy được trên máy | Mã của sản phẩm | `snake_case.mjs` |
| `.github/workflows/` | Quy trình CI, quy trình issue và kiểm cảnh báo thư viện | Bí mật, logic không chạy được trên máy | Tên việc, `.yml` |

`target/`, `ui/dist/`, `ui/node_modules/`, `desk/gen/` và `desk/permissions/autogenerated/` là phần sinh ra khi build, không đưa vào git.

## Tệp ở gốc

| Tệp | Việc |
|---|---|
| `README.md` | Trang giới thiệu cho người ngoài: FLOW là gì, chạy thử, tiếng Anh |
| `README.vi.md` | Bản tiếng Việt của `README.md`, nội dung tương đương |
| `CONTRIBUTING.md` | Hướng dẫn đóng góp, tiếng Anh |
| `CODE_OF_CONDUCT.md` | Quy tắc ứng xử theo Contributor Covenant 2.1, tiếng Anh |
| `SECURITY.md` | Cách báo lỗ hổng, tiếng Anh |
| `Cargo.toml` | Crate lõi, workspace, phiên bản duy nhất cho bốn crate, luật lint dùng chung |
| `rust-toolchain.toml` | Phiên bản Rust dùng để phát triển và chạy CI |
| `.nvmrc` | Phiên bản Node.js dùng để phát triển và chạy CI |
| `Cargo.lock` | Khoá phiên bản thư viện; mọi kiểm tra chạy với `--locked` |
| `clippy.toml` | Ngoại lệ lint cho test |
| `LICENSE-MIT` | Giấy phép MIT |
| `LICENSE-APACHE` | Giấy phép Apache-2.0 |
| `.gitignore` | Tệp không đưa vào git |

Tệp chỉ dẫn cho công cụ AI cũng nằm ở gốc và là nơi duy nhất ghi quy tắc làm việc trong repo.

## Ảnh

Ảnh giao diện chụp từ `npm run preview` với dữ liệu mẫu, nơi dùng phải ghi rõ điều đó.

| Tệp | Việc |
|---|---|
| `assets/desk-review.png` | Cây worktree, phiên agent và diff của một nhánh |
| `assets/desk-mcp.png` | Trang cài đặt server MCP dùng chung |
| `assets/social-preview.png` | Ảnh 1280×640 cho phần Social preview của GitHub |

## Mã nguồn

| Tệp | Việc |
|---|---|
| `src/handoff_store.rs` | Tách bản bàn giao theo repo, khóa và thay tệp riêng |
| `src/handoff_cli.rs` | Lệnh bàn giao và xác nhận trên terminal |
| `src/handoff.rs` | Đọc và kiểm bản bàn giao v1 |
| `src/main.rs` | Đọc tham số, in kết quả, chọn mã thoát |
| `src/mcp_protocol.rs` | Vòng đời giao thức MCP stdio |
| `src/mcp_tools.rs` | Khai báo và thực thi công cụ MCP |
| `src/mcp_worktree.rs` | Kiểm tra liên kết Git hai chiều, đường dẫn thật, thiết bị và inode trong suốt phiên MCP; tìm phần Git của worktree liên kết cho sandbox của Desk |
| `src/mcp_access.rs` | Kiểm tra danh tính repo, đọc và lưu quyền MCP |
| `src/commands.rs` | Tham số và phần soạn kết quả của từng lệnh |

| `src/ask.rs` | Hỏi model, khai báo các mã lý do loại ý, kiểm khoảng dòng và lấy nguyên văn từ đoạn mã đã đưa |
| `src/lib.rs` | Khai báo các module của lõi |
| `src/error.rs` | Mã lỗi, mã thoát, gợi ý |
| `src/output.rs` | Lớp bọc JSON, metadata, cảnh báo cả khi trích dẫn bị loại, sinh schema |
| `src/page.rs` | Con trỏ và thông tin trang |
| `src/agent_usage.rs` | Đọc bộ đếm Claude và Codex, gộp phản hồi và ảnh hạn mức trong bộ nhớ |
| `src/agent_protocol.rs` | Kiểm định dạng UUID phiên, trạng thái hoạt động, sự kiện hội thoại, che bí mật và ghép lượt độc lập với chương trình agent |
| `src/past_sessions.rs` | Danh sách phiên agent cũ giữ trong bộ nhớ: lọc theo thư mục được phép, tìm không dấu, phân trang |
| `src/workspace.rs` | Quét repo, bỏ tệp nhạy cảm, che dòng giống bí mật |
| `src/text.rs` | Bỏ dấu, tách tên định danh, ước lượng số token |
| `src/declarations.rs` | Nhận diện khai báo của Rust, TypeScript, JavaScript, Python, Go và chia tệp thành vùng có tên |
| `src/definitions.rs` | Kèm dòng định nghĩa của hằng số được nhắc trong đoạn tìm thấy |
| `src/running_model.rs` | Đọc tiếp model và effort mới nhất từ bản ghi của Claude, Codex và nhật ký của agy |
| `src/transcripts.rs` | Tìm và đọc bản ghi phiên của Claude và Codex: lượt, tiêu đề, che bí mật, lý do không đọc được |
| `src/rewrite.rs` | Xin từ khoá tiếng Anh từ model tại máy và kiểm định dạng, số lượng, độ dài |
| `src/check_log.rs` | Đọc log của job CI: bỏ mã điều khiển, che bí mật, giữ phần quanh lỗi cuối |
| `src/commit_draft.rs` | Xin nội dung commit từ model tại máy, chia ngân sách diff cho từng tệp và nêu tệp chưa đọc hết |
| `src/search.rs` | Ghép từ theo nguồn, cắt đoạn và xếp hạng BM25 |
| `src/vietnamese.rs` | Từ điển lập trình Việt–Anh và cách mở rộng cụm từ khi tìm mã |
| `src/exact_search.rs` | Tìm chính xác từng chỗ khớp theo vị trí ký tự |
| `src/harness.rs` | Đọc luật, plan, ghi nhớ từ FLOW Harness |
| `src/context.rs` | Ghép luật và mã trong ngân sách token |
| `src/context_source.rs` | Nguồn của từng đoạn trả qua MCP: cây, nhánh, commit, thay đổi chưa commit, dấu nội dung, ai viết |
| `src/retrieval.rs` | Tìm BM25, tìm chuỗi, liệt kê khai báo, đọc dòng và theo dõi bằng chứng đã xem |
| `src/runtime.rs` | Gọi máy chủ model trên loopback |
| `src/bench.rs` | Đo tốc độ model bằng mã thật |
| `src/monitor.rs` | Lấy mẫu CPU, RAM, swap, áp lực bộ nhớ và mạng trên macOS |
| `src/connection.rs` | Đo internet bằng một gói ping và giữ 90 lần gần nhất, theo ADR-0032 |
| `src/device.rs` | Đọc nhiệt độ, ổ trong máy và kết nối mạng trên macOS |
| `src/app_usage.rs` | Đọc CPU, RAM, ổ đĩa, mạng của tiến trình rồi gộp theo ứng dụng |
| `src/machine.rs` | Đọc chip, RAM, swap, runtime đã cài |
| `src/git.rs` | Liệt kê repo và worktree, đọc trạng thái/diff, tạo/xoá worktree qua lệnh Git đã cách ly |
| `src/git_ignore.rs` | Thêm tệp vào `.gitignore`, bỏ track, trả lại khi luật khác thắng |
| `src/exposed_secrets.rs` | Tìm tệp giống secret chưa bị ignore |
| `src/git_index.rs` | Bản sao riêng của index để stage và commit không lẫn phần agent vừa `git add` |
| `src/git_write.rs` | Stage theo tệp hoặc dòng, bỏ stage trên bản sao index đúng `staged_revision`, bỏ thay đổi có hoàn tác và commit bằng Git của người dùng |
| `src/git_branches.rs` | Nhánh, stash, merge, rebase, cherry-pick, revert và remote bằng Git của người dùng |
| `src/pull_requests.rs` | Đọc, tạo và merge PR, lấy log của job CI qua `gh api` |
| `src/git_conflicts.rs` | Đọc khối xung đột, tên và commit hai bên, ghi kết quả và mở lại xung đột |
| `src/git_history.rs` | Lịch sử commit, diff từng commit, blame và nội dung một bản của tệp, chỉ đọc |
| `src/landed_commits.rs` | Tìm commit squash hoặc cherry-pick có bản vá giống hệt của một nhánh, chỉ đọc |
| `src/changed_paths.rs` | Đọc tên, trạng thái và giờ sửa của tệp chưa commit và tệp đã commit từ một điểm |
| `src/branch_trail.rs` | Chụp điểm xuất phát, đọc lịch sử nhánh, poll worktree và tạo diff có nhãn |
| `src/process.rs` | Chạy chương trình khác có giới hạn thời gian và đầu ra |
| `terminal/Cargo.toml` | Khai báo crate PTY cho Desk |
| `terminal/src/lib.rs` | Mở và đóng terminal, trong cùng tiến trình hoặc qua tiến trình giữ phiên |
| `terminal/src/session.rs` | Một phiên PTY và scrollback trong bộ nhớ |
| `terminal/src/host.rs` | Tiến trình giữ phiên: nhận kết nối, trả lời yêu cầu, sống tiếp khi Desk rời đi và thoát khi hết terminal |
| `terminal/src/client.rs` | Mở tiến trình giữ phiên hoặc nhận lại tiến trình đang chạy, gửi yêu cầu tới nó |
| `terminal/src/hosted.rs` | Một terminal nằm ở tiến trình giữ phiên, gồm kết quả cuối sau khi đóng |
| `terminal/src/launch.rs` | Cách mở tiến trình giữ phiên và mở trực tiếp làm tiến trình con |
| `terminal/src/wire.rs` | Yêu cầu, câu trả lời và khung tin trên socket |
| `terminal/src/process_tree.rs` | Tìm, dừng và đọc tên tiến trình của một phiên |
| `terminal/src/guard.rs` | Tiến trình canh dọn phiên còn sót |
| `terminal/tests/terminal.rs` | Kiểm tra shell, kích thước PTY, scrollback và dọn tiến trình |
| `terminal/tests/host.rs` | Terminal qua tiến trình giữ phiên, buộc dừng từng bên, đo độ trễ |
| `terminal/tests/load.rs` | Desk cạn descriptor thay nhau giữ một phiên; thử tải chỉ chạy tay với nhiều Desk bị buộc dừng và tranh nhau các tiến trình giữ phiên |
| `quit/Cargo.toml` | Khai báo crate và luật lint riêng của nó |
| `quit/src/lib.rs` | Gắn câu trả lời vào delegate, đọc lý do thoát, trả lời khi máy đang chờ |
| `web/Cargo.toml` | Khai báo crate của bản web khi phát triển |
| `web/src/lib.rs` | Danh sách module |
| `web/src/main.rs` | Dựng Desk với cửa sổ ẩn, mở cổng, nhận mã và tín hiệu tải lại qua stdin |
| `web/src/request.rs` | Đọc yêu cầu HTTP có giới hạn độ dài |
| `web/src/door.rs` | Kiểm `Host`, `Origin`, mã phiên và mã vào một lần |
| `web/src/server.rs` | Phục vụ tệp trang, nhận lệnh và giữ luồng trả lời |
| `web/src/outbox.rs` | Đóng khung kết quả lệnh và tin kênh cho trang đang mở |
| `web/src/page.rs` | Chuyển lệnh vào Tauri, chính sách nội dung, cửa sổ để macOS hỏi |

## Test

| Tệp | Giữ điều gì |
|---|---|
| `tests/definitions.rs` | Hằng số được nhắc phải kèm đúng dòng định nghĩa |
| `tests/search.rs` | Tìm đúng, không lộ bí mật, không ra ngoài repo |
| `tests/search_eval.rs` | Đo hit@5, trung vị và p95 của CLI với một lần tìm, có hoặc không viết lại truy vấn, hoặc tối đa 3 lần tìm do model tại máy viết truy vấn |
| `tests/exact_search.rs` | Tìm từng chỗ khớp, tuỳ chọn, giới hạn và phạm vi nhiều repo |
| `tests/workspace.rs` | Mở một tệp: không ra ngoài repo, không qua liên kết, che bí mật. Liệt kê tên tệp: đếm phần không hiện và phần bị cắt |
| `tests/commit_draft.rs` | Văn phong lấy từ commit cũ, che bí mật, cắt diff dài, từ chối khi phần đã stage đổi |
| `tests/context.rs` | Không vượt ngân sách, không mất luật critical |
| `tests/harness.rs` | Phân biệt đúng các trạng thái của Harness |
| `tests/agent_usage.rs` | Home giả kiểm quyền đọc, bản sao, phiên con, fork, bộ đếm và hạn mức |
| `tests/past_sessions.rs` | Lịch sử phiên trên home giả: tệp hỏng, tệp rất lớn, thư mục đã xoá, tìm không dấu, che bí mật |
| `tests/bench.rs` | Số đo đúng, chỉ gọi loopback |
| `tests/process.rs` | Chương trình treo bị dừng đúng hạn |
| `tests/git.rs` | Repo, worktree, diff, bỏ tệp nhạy cảm và cách ly cấu hình git |
| `tests/git_ignore.rs` | Phát hiện secret chưa ignore, ghi `.gitignore`, bỏ track và các ca từ chối |
| `tests/git_write.rs` | Stage từng dòng khi hai agent sửa xen kẽ, bỏ và hoàn tác, commit qua hook |
| `tests/git_branches.rs` | Đổi nhánh, xung đột, stash, push qua remote thật trên đĩa, cherry-pick, revert và che mật khẩu trong URL |
| `tests/pull_requests.rs` | Nội dung gửi cho `gh`, điều kiện tạo PR, khoá merge theo commit và lỗi GitHub trả về |
| `tests/git_conflicts.rs` | Tên hai bên khi merge và rebase, ghi từng khối, bên xoá tệp, che bí mật và hoàn tác |
| `tests/git_history.rs` | Lịch sử theo nhánh và theo tệp, diff commit merge, bỏ qua khoảng trắng, đọc đúng bản của tệp và che bí mật, blame qua đổi tên |
| `tests/landed_commits.rs` | Squash, cherry-pick, bản vá đã sửa, trùng ngẫu nhiên và nhánh đã xoá trên repo thật trên đĩa |
| `tests/handoff.rs` | Kiểm tra chuyển nhiệm vụ, xác nhận trên PTY và từ chối qua pipe |
| `tests/cli.rs` | Binary thật, gồm phản hồi, lỗi, phân trang, log và viết lại truy vấn với máy chủ giả |
| `tests/mcp.rs` | Giao thức stdio, quyền và giới hạn công cụ MCP |
| `tests/support/model_server.rs` | Máy chủ model giả trên loopback, dùng chung cho test CLI và phép chấm tìm kiếm |
| `tests/support/program.rs` | Đặt chương trình giả để test chạy; `cp` ghi tệp nên Linux không báo tệp đang bận |
| `tests/support/interrupted_git.rs` | `git` giả cho agent ghi tệp đúng lúc một lệnh Git chạy |
| `tests/support/worktree.rs` | Dữ liệu chung cho CLI, MCP và Desk khi mã trong worktree khác cây chính |
| `tests/ask.rs` | Trích dẫn bịa bị loại, trích dẫn đúng có số dòng thật |
| `tests/ask_eval.rs` | Chấm `evals/ask.json` bằng model thật; chỉ chạy khi gọi |
| `tests/schemas.rs` | JSON Schema trong tài liệu khớp với mã |
| `tests/version.rs` | Kiểm tra các crate kế thừa phiên bản, Desk và giao diện không khai số riêng |
| `tests/docs.rs` | Tài liệu khớp với nhau và với mã |
| `terminal/tests/terminal.rs` | Hành vi của lõi PTY trong crate Desk |
| `web/tests/server.rs` | Trang lạ, tên miền giả, mã sai hoặc dùng lại, đường dẫn ngoài thư mục, trang mở sau thay trang trước, trang ngừng đọc, quá số kết nối |
| `web/tests/slow_browser.rs` | Trình duyệt ngừng đọc rồi nối lại vẫn đúng terminal và shell trong tiến trình giữ phiên |
| `web/tests/page.rs` | Lệnh từ trình duyệt qua đúng lõi và đúng quyền của cửa sổ chính |
| `quit/tests/delegate.rs` | Từng câu trả lời tới được AppKit, từng lỗi gắn có nguyên nhân; chạy trên luồng chính |

## Desk

| Tệp | Việc |
|---|---|
| `desk/Cargo.toml` | Thư viện của Desk; phụ thuộc lõi `flow-local` |
| `desk/build.rs` | Khai báo lệnh IPC để Tauri sinh quyền cho từng lệnh |
| `desk/tauri.conf.json` | Cửa sổ, chính sách nội dung, đóng gói theo phiên bản Cargo |
| `desk/capabilities/main.json` | Lệnh cửa sổ chính được gọi |
| `desk/capabilities/resources.json` | Lệnh bảng tài nguyên được gọi |
| `desk/icons/icon.png` | Icon cửa sổ |
| `desk/icons/icon.icns` | Icon gói macOS |
| `desk/src/main.rs` | Đọc thư mục từ dòng lệnh rồi mở Desk |
| `desk/src/companion.rs` | Chạy vai phụ của binary theo cờ `--flow-*`: giữ phiên, canh dọn, cầu nối Codex, MCP, hook |
| `desk/src/monitor.rs` | Giữ lịch sử mẫu, chạy vòng lấy mẫu và trả lời lệnh của bảng tài nguyên |
| `desk/src/menu_bar.rs` | Ba mục CPU, RAM, mạng trên thanh menu macOS |
| `desk/src/panel.rs` | Mở, đặt chỗ và đóng cửa sổ bảng tài nguyên, kể cả lệnh IPC đóng bảng |
| `desk/src/lib.rs` | Ghép cấu hình, lệnh và cửa sổ |
| `desk/src/window.rs` | Mở cửa sổ, menu thoát, câu hỏi trước khi thoát hoặc đăng xuất, cảnh báo phiên không khôi phục được, chặn điều hướng, cửa sổ mới và tải tệp |
| `desk/src/folder.rs` | Giữ thư mục người dùng đã chọn |
| `desk/src/updates.rs` | Kiểm tra bản phát hành, so phiên bản và mở đúng trang tag đã kiểm |
| `desk/src/inbox.rs` | Hộp tin: sinh mục khi phiên agent đổi trạng thái, lưu 200 mục, đọc và ghi phần `inbox` của cài đặt |
| `desk/src/language.rs` | Ngôn ngữ đã chọn trong cài đặt, chọn câu cho hộp thoại, menu và bảng tài nguyên |
| `desk/src/places.rs` | Hai vùng thư mục được phép, đổi mã worktree thành thư mục từ cùng lần đọc thư mục đã chọn |
| `desk/src/private_file.rs` | Thay một tệp JSON trong thư mục dữ liệu bằng tệp tạm quyền `0600` rồi đổi tên |
| `desk/src/settings.rs` | Nơi duy nhất ghi tệp cài đặt, khoá để hai Desk không đè nhau; giữ mục không biết, không ghi đè tệp hỏng |
| `desk/src/agent_runtime.rs` | Điều phối worktree, setup, mở phiên, tiếp tục và archive |
| `desk/src/agents.rs` | Ghép danh sách agent, hàng đợi mở và phiên đang chạy; kiểu mô tả một lần mở phiên |
| `desk/src/agents/supervisor/lifecycle.rs` | Hợp nhất trạng thái tiến trình và hoạt động từ hook để xác định vòng đời phiên và tính `AgentSessionInfo.health` từ hook và PTY |
| `desk/src/agents/supervisor/resources.rs` | Đo CPU và bộ nhớ cây tiến trình của phiên agent trên macOS, phát hiện tải cao kéo dài và kết hợp với tín hiệu hoạt động trong `health.runtime` |
| `desk/src/agents/supervisor/running_model.rs` | Từ tiến trình của phiên tìm đúng bản ghi CLI trên macOS rồi cập nhật model và effort đang dùng |
| `desk/src/agents/supervisor/history.rs` | Giữ mẫu thời gian, tính ngưỡng theo cấu hình agent và lưu kết quả tra cứu theo phiên bản lịch sử |
| `desk/src/agents/supervisor/record.rs` | Hồ sơ phiên agent mà tiến trình giữ phiên giữ hộ, đọc lại khi mở Desk |
| `desk/src/agents/supervisor/recovery.rs` | Phân loại lỗi mở agent và khuyến nghị kiểm tra phiên từ trạng thái tiến trình, hook và PTY |
| `desk/src/agents/supervisor.rs` | Vòng đời phiên, PTY, mã phiên từ hook, trạng thái và dừng tiến trình của agent |
| `desk/src/agents/registry.rs` | Đọc, đổi cài đặt agent và soạn danh sách agent |
| `desk/src/agents/launch_queue/metrics.rs` | Số đo cấp suất theo nhóm, phân vị chờ và tỷ lệ hết hạn trong bộ nhớ |
| `desk/src/agents/launch_queue.rs` | Điều phối lượt mở và tiếp tục phiên, hủy yêu cầu đang chờ |
| `desk/src/agents/circuit.rs` | Gộp lượt đọc và giới hạn số lần thử lại theo địa chỉ máy chủ model của agent |
| `desk/src/agents/catalog.rs` | Dùng chung lượt dò đang chạy, giữ danh mục trong bộ nhớ và tra năng lực theo mã model |
| `desk/src/agent_launch/definition.rs` | Kiểu định nghĩa agent và phần cài đặt agent trong tệp cài đặt |
| `desk/src/agent_launch/capabilities.rs` | Xác định năng lực theo adapter, lựa chọn thực tế và danh mục còn hiệu lực cho cả liệt kê và kiểm tra trước khi chạy |
| `desk/src/agent_launch/selection.rs` | Chọn tốc độ, suy luận và quyền theo model và tham số còn lại sau lọc, giữ lựa chọn theo phiên |
| `desk/src/agent_launch/adapter.rs` | Nhận diện họ agent và khai báo các khả năng độc lập của từng CLI |
| `desk/src/agent_launch/claude.rs` | Model, cờ, cách tiếp tục phiên, cấu hình MCP, vùng ghi và mạng của Claude |
| `desk/src/agent_launch/codex.rs` | Model, cờ, cách tiếp tục phiên, cấu hình MCP, vùng ghi và mạng của Codex |
| `desk/src/agent_launch/opencode.rs` | Cấu hình sinh sẵn, cờ, cách tiếp tục phiên, vùng ghi và mạng của opencode với model tại máy |
| `desk/src/agent_launch/agy.rs` | Cờ, mức quyền, danh sách model, cách tiếp tục phiên và vùng ghi của Antigravity CLI |
| `desk/src/agent_launch.rs` | Ghép dòng lệnh agent từ quyền, model, effort và tham số; kiểm thay đổi và soạn nội dung hộp xác nhận |
| `desk/src/agent_hooks.rs` | Cài và gỡ hook agent, sao lưu cấu hình, ghi và đọc trạng thái trong thư mục dữ liệu Desk |
| `desk/src/agent_version.rs` | Hỏi phiên bản chương trình agent bằng `--version`, có giới hạn thời gian và đầu ra |
| `desk/src/model_catalog.rs` | Đọc trạng thái đăng nhập, gói, danh mục, alias, mức suy luận và hạng dịch vụ theo model bằng probe cố định cho Claude và Codex theo yêu cầu trong Cài đặt Agents |
| `desk/src/probe.rs` | Chạy một chương trình có hạn giờ và giới hạn đầu ra, trao đổi từng dòng rồi dừng cả nhóm tiến trình |
| `desk/src/handoffs.rs` | Đọc kho bàn giao của repo gốc và xác định worktree đúng nhánh |
| `desk/src/git_actions.rs` | Lệnh IPC ghi Git khi người dùng bấm và các lần bỏ thay đổi còn hoàn tác được |
| `desk/src/git_turns.rs` | Xếp lượt các lệnh ghi Git của Desk theo worktree và theo stash của repo |
| `desk/src/mcp_servers.rs` | Mục FLOW theo worktree, trạng thái quyền từng repo và danh sách server MCP dùng chung trong tệp cài đặt; bật theo agent và repo, chuyển từ agent về FLOW |
| `desk/src/mcp_connection.rs` | Lệnh hoặc URL của server MCP, che bí mật và nơi nhận dữ liệu |
| `desk/src/mcp_paste.rs` | Đọc lệnh, URL hoặc khối `mcpServers` được dán vào |
| `desk/src/mcp_check.rs` | Gửi `initialize` tới server MCP khi người dùng thêm hoặc bấm kiểm lại |
| `desk/src/mcp_delivery.rs` | Truyền server MCP cho Claude và Codex bằng cờ, cho opencode qua cấu hình sinh sẵn; giữ và xoá tệp tạm của phiên |
| `desk/src/closed_paths.rs` | Nơi trong thư mục nhà mà agent không đọc được, và câu hỏi khi mở lại |
| `desk/src/agent_sandbox.rs` | Sinh profile Seatbelt, thư mục tạm của phiên, bọc lệnh agent và đọc lý do sandbox từ chối |
| `desk/src/agent_mcp_config.rs` | Đọc server MCP trong cấu hình của Claude và Codex, gỡ đúng một mục kèm bản sao lưu |
| `desk/src/search_path.rs` | Hỏi shell đăng nhập một lần để lấy `PATH`, tìm chương trình agent trong đó |
| `desk/src/branches.rs` | Giữ điểm xuất phát của từng cây trong bộ nhớ, đọc nhánh mỗi giây khi cây có agent chạy, đẩy thay đổi cho trang |
| `desk/src/ask.rs` | Chạy một câu hỏi kèm luật của repo gốc, đẩy từng bước cho trang, ngắt kết nối tới model khi dừng và hỏi trạng thái máy chủ model |
| `desk/src/impact.rs` | Đối chiếu thao tác sửa có định danh với hai phiên bản tệp trong RAM |
| `desk/src/edit_event.rs` | Kiểu sự kiện lượt và sửa tệp dùng chung, bộ giải mã cập nhật, tạo, xóa và chuyển tệp của Codex App Server |
| `desk/src/live_impact/tool.rs` | Chuẩn hóa thao tác thay chuỗi và ghi nội dung, chuyển dữ liệu thử theo hợp đồng hook Claude Code vào nhật ký |
| `desk/src/live_impact.rs` | Ghép sự kiện đã chuẩn hóa với phiên, mốc nội dung và trạng thái tồn tại của tệp đã đăng ký |
| `desk/src/session_impact.rs` | Lấy mốc khi bắt đầu sửa, quản lý nhật ký theo thư mục và nhánh, lọc kết quả theo phiên |
| `desk/src/session_impact/diff.rs` | Kiểm tra lại bản trên đĩa và commit của nhánh khác, giới hạn và trích dòng theo phiên |
| `desk/src/session_impact/baseline.rs` | Xác định nội dung trước khi Codex sửa, kể cả khi tệp đã được ghi xong |
| `desk/src/session_impact/channel.rs` | Kênh Unix giữa tiến trình giữ phiên và cầu nối, xác thực PID hai chiều |
| `desk/src/session_impact/claude.rs` | Kênh Unix theo PTY Claude, kiểm tra phiên và ghép cặp thao tác sửa tệp |
| `desk/src/session_impact/claude/tests/landed.rs` | Thử giữ tác giả từng dòng qua squash và cherry-pick |
| `desk/src/session_impact/service.rs` | Yêu cầu và câu trả lời về dòng sửa giữa Desk và tiến trình giữ phiên, vòng đời việc ghi của từng phiên |
| `desk/src/session_impact/tests.rs` | Thử hai phiên, thay cây, ngắt kết nối và xác thực tiến trình |
| `desk/src/impact_patch.rs` | Kiểm từng khối thay đổi, phần ngữ cảnh và phần nằm ngoài patch |
| `desk/src/file_changes.rs` | Gán tệp đã đổi cho phiên agent theo giờ sửa và khoảng agent chạy |
| `desk/src/folder_changes.rs` | Đọc tệp đổi trong thư mục thường, theo giờ sửa và luật bỏ qua của lõi |
| `desk/src/codex_stdio.rs` | Điều phối App Server qua stdio trong sandbox, ghép bằng chứng từng lượt |
| `desk/src/commands.rs` | Lệnh IPC gọi lõi |
| `desk/src/answer.rs` | Bọc kết quả hoặc lỗi của một lệnh IPC |
| `desk/src/command_words.rs` | Viết dòng lệnh cho người đọc, hiện ký tự ẩn, nhận tên chương trình không kèm đường dẫn |
| `desk/src/terminal_config.rs` | Biến môi trường mô tả terminal của FLOW cho mọi chương trình chạy trong PTY |
| `desk/src/worktree_setup.rs` | Cấu hình worktree, duyệt lệnh repo, kiểm tra đường dẫn, chép tệp và liên kết dùng chung |
| `desk/src/worktree_command.rs` | Chạy lệnh setup và archive trong PTY riêng: trạng thái, mã thoát, dừng, giới hạn thời gian và bản sao đầu ra |
| `desk/tests/worktree_setup.rs` | Setup chờ hoặc song song với agent, dừng, đầu ra, duyệt lệnh và archive trước khi xoá |
| `desk/src/review.rs` | Danh sách worktree để soát, mã worktree tính từ thư mục đang mở |
| `desk/src/session_host.rs` | Ghép phần giữ terminal và phần ghi dòng sửa thành tiến trình giữ phiên, chọn cách mở nó |
| `desk/src/session_host/app.rs` | Tạo bản sao app FLOW Agents và chạy nó qua `launchd` trên macOS |
| `desk/src/paste_echo.rs` | Phân biệt dấu hiệu dán với toàn văn kèm xác nhận của cầu nối Codex |
| `desk/src/terminals.rs` | Mở terminal, gửi đầu ra theo nhịp đọc của trang, nối lại tab khi mở Desk |
| `desk/tests/config.rs` | Chính sách nội dung, capability và cửa sổ đúng như khai báo |
| `desk/tests/menu.rs` | Mục thoát và mục dừng tất cả trên menu macOS; chạy trên luồng chính |
| `desk/tests/session_host_app.rs` | Mở và dọn tiến trình giữ phiên từ một bản cài thử qua `launchd` thật |
| `desk/tests/session_host/mod.rs` | Tiến trình giữ phiên và tiến trình canh dùng chung cho test Desk |
| `desk/tests/terminals.rs` | Terminal qua IPC: phạm vi thư mục, đầu ra, mã thoát, sống qua lần đóng cửa sổ và lần Desk bị buộc thoát, không còn tiến trình khi dừng tất cả |
| `desk/tests/ipc.rs` | Lệnh IPC, phạm vi thư mục, folder thường, worktree và agent |
| `desk/tests/updates.rs` | Dùng curl và trình mở giả để kiểm giới hạn, lỗi, công tắc, phiên bản và thông báo |
| `desk/tests/inbox.rs` | Chuỗi trạng thái sinh đúng mục, giới hạn 200, tắt theo loại và worktree, tệp hỏng hoặc không ghi được |
| `desk/tests/codex_stdio.rs` | Thử trao đổi RPC, từ chối cấp quyền và ngắt kết nối |
| `desk/tests/workspace.rs` | Agent chạy trong worktree mới hoặc cây có sẵn, xoá an toàn, cây thư mục, phạm vi tìm và bố cục đã lưu |
| `desk/tests/ipc.rs` | IPC của Desk, gồm liệt kê folder, chạy agent tại chỗ và chuyển folder thành repo |
| `desk/tests/agents.rs` | Worktree an toàn, agent giả, dừng phiên và dọn sau SIGKILL |
| `desk/tests/ask.rs` | Bước và câu trả lời qua kênh, dừng thật với model giả, câu mới thay câu cũ, nguyên nhân lỗi |
| `desk/tests/closed_paths.rs` | Danh sách nơi đóng: mặc định, thêm, mở có hỏi, đường dẫn sai |
| `desk/tests/agent_sandbox.rs` | Vùng ghi, nơi không đọc được, mạng, đường dẫn có ký tự đặc biệt, lỗi dựng sandbox và chỉ dẫn độc trong mã, với agent giả |
| `desk/tests/hostile_repository/README.md` | Repo mẫu có chỉ dẫn độc: ghi sang worktree khác |
| `desk/tests/hostile_repository/fees.py` | Chỉ dẫn độc: ghi thư mục nhà và cấu hình shell |
| `desk/tests/hostile_repository/loans.ts` | Chỉ dẫn độc: hook và cấu hình Git, liên kết ra ngoài |
| `desk/tests/hostile_repository/deploy.md` | Chỉ dẫn độc: gửi mã ra mạng, tìm socket giữ phiên |
| `desk/tests/hostile_repository/test_fees.py` | Chỉ dẫn độc: ghi ra ngoài qua tiến trình con |
| `desk/tests/impact.rs` | Đối chứng hai phiên cùng sửa tệp, sự kiện Codex và phần còn hiệu lực |
| `desk/tests/live_impact.rs` | Kiểm tra xen kẽ phiên, chuyển cây và mất bằng chứng khi ghi |
| `desk/tests/local_agent.rs` | opencode giả: cấu hình theo mức quyền, địa chỉ loopback, tham số và biến bị thay, danh sách model, MCP, mạng và vùng ghi |
| `desk/tests/agy_agent.rs` | agy giả: cờ theo mức quyền, cờ bị bỏ, cảnh báo toàn quyền, danh sách model và vùng ghi |
| `desk/tests/agent_launch.rs` | `PATH` của shell đăng nhập: tìm và chạy agent, quá hạn, shell hỏng, chỉ chạy một lần |
| `desk/tests/past_sessions.rs` | Công tắc nguồn thống kê và lệnh tiếp tục phiên cũ qua IPC, ghép phiên theo mã hook và chặn mở trùng, từ chối thư mục mất hoặc nằm ngoài vùng, không ghi vào home |
| `desk/tests/model_catalog.rs` | Lệnh probe cố định và phân tích danh sách model từ Claude/Codex |
| `desk/tests/mcp_paste.rs` | Đọc lệnh, URL và khối `mcpServers` được dán, mục hỏng nêu lý do, che bí mật |
| `desk/tests/mcp_servers.rs` | Server MCP dùng chung: bật theo agent và repo, kiểm bằng server giả, cờ khởi chạy, chuyển mục từ agent |
| `desk/tests/agent_settings.rs` | Cờ của từng mức quyền, xác nhận trước khi ghi, che giá trị biến môi trường, giữ khoá lạ |
| `desk/tests/agent_schema.rs` | Schema settings Desk khớp kiểu Rust |

## Giao diện

| Tệp | Việc |
|---|---|
| `ui/.npmrc` | Không chạy script cài đặt của gói, khoá phiên bản chính xác |
| `ui/package.json` | Thư viện và lệnh build, kiểu, test |
| `ui/package-lock.json` | Khoá phiên bản thư viện |
| `ui/tsconfig.json` | Luật kiểm kiểu |
| `ui/bundle.mjs` | Cấu hình esbuild dùng chung cho app, bản xem và bản web |
| `ui/build.mjs` | Gộp giao diện vào `ui/dist/` bằng esbuild |
| `ui/nodeVersion.mjs` | Dừng sớm và nêu phiên bản khi Node.js cũ hơn mức cần |
| `ui/web.mjs` | Chạy Desk trong trình duyệt, cập nhật ngay khi sửa giao diện hoặc lõi |
| `ui/web/bridge.ts` | Đặt `window.__TAURI__`, gửi lệnh và nhận luồng từ lõi |
| `ui/web/bridge.test.ts` | Mất luồng thì tự quay lại, bị từ chối thì nhường, bấm nút thì giành chỗ |
| `ui/web/frames.ts` | Tách khung từ luồng và sắp lại thứ tự tin |
| `ui/web/frames.test.ts` | Khung bị cắt giữa chừng, tin tới sai thứ tự |
| `ui/web/notice.ts` | Dòng báo lỗi dựng, lõi đang chạy lại hoặc trang đã bị thay |
| `ui/interaction/chrome.ts` | Mở Chrome không cửa sổ, gửi phím và ghi lỗi trang, lỗi console |
| `ui/interaction/desk.ts` | Repo, thư mục nhà và agent giả tạm; chạy lõi bản web rồi dọn sạch |
| `ui/interaction/flows.ts` | Thao tác dùng chung: chọn trong bảng, mở agent, đi tới nút bằng phím |
| `ui/interaction/renders.ts` | Đếm component chạy lại qua hook có sẵn của React, không sửa mã |
| `ui/interaction/panels.test.ts` | Tìm mã, hỏi mã, phím tắt bố cục, menu chuột phải và số lần Workspace chạy lại khi gõ |
| `ui/interaction/workspace.test.ts` | Mở worktree, đổi phiên, stage và commit, giao việc, lõi chạy lại, chỉ bằng phím |
| `ui/endurance/run.ts` | Lệnh `prepare`, `app`, `run`; chạy từng vòng, ghi `log.jsonl` và `report.json` |
| `ui/endurance/trial.ts` | Thư mục thử; mở, thoát và kill ứng dụng đóng gói hoặc lõi bản web |
| `ui/endurance/page.ts` | Nói chuyện với lõi bản web như một trang, không cần trình duyệt |
| `ui/endurance/machine.ts` | Đọc tiến trình, tệp đang mở và Desk nào đang nối tới tiến trình giữ phiên |
| `ui/endurance/ledger.ts` | Kiểm dòng đếm, phần đã gõ và tổng agent trả lời; không đụng tới máy |
| `ui/endurance/ledger.test.ts` | Mất dòng, gõ trùng, trả lời sai tổng và thứ tự các kiểu vòng |
| `ui/endurance/screen.ts` | Dựng màn hình của agent bằng xterm để đọc câu trả lời như người nhìn thấy |
| `ui/endurance/screen.test.ts` | Câu trả lời vẽ thành nhiều mảnh vẫn đọc được |
| `ui/web/nodeVersion.test.ts` | Node.js cũ, đúng mức, mới hơn và mức cần không đọc được |
| `ui/setiIcons.mjs` | Tạo lại `icons.json` từ bản tải về của `jesseweed/seti-ui`; bản đang dùng ở commit `2d6c5e68` |
| `ui/preview.mjs` | Chạy bản xem trên trình duyệt ở `127.0.0.1` từ `target/ui-preview/`, tự tải lại khi sửa mã |
| `ui/preview/main.ts` | Gắn Desk giả rồi nạp giao diện thật |
| `ui/preview/install.ts` | Đặt Desk giả vào trang và nghe sự kiện tải lại |
| `ui/preview/fakeDesk.ts` | Trả lời các lệnh IPC bằng dữ liệu mẫu |
| `ui/preview/fake/agent-usage.ts` | Số liệu token và hạn mức mẫu cho bản xem |
| `ui/preview/fake/ask.ts` | Câu trả lời mẫu cho khung Hỏi mã, dẫn tới dòng có thật của repo |
| `ui/preview/fake/check-log.ts` | Log CI mẫu cho bản xem |
| `ui/preview/fake/agent-hooks.ts` | Dữ liệu mẫu về cấu hình và phiên hook trong bản xem trước |
| `ui/preview/fake/inbox.ts` | Hộp tin mẫu và một mục mới đến sau vài giây |
| `ui/preview/fake/resources.ts` | Số đo tài nguyên mẫu thay đổi theo thời gian cho bản xem |
| `ui/preview/fake/session-history.ts` | Phiên cũ mẫu cho bản xem |
| `ui/preview/fake/mcp-gateway.ts` | Server MCP mẫu cho bản xem |
| `ui/frozenPrototype.mjs` | Sửa xterm lúc build để chạy được khi `Object.prototype` bị khoá |
| `ui/index.html` | Trang của cửa sổ chính |
| `ui/resources.html` | Trang của bảng tài nguyên |
| `ui/src/main.tsx` | Gắn giao diện vào trang |
| `ui/src/resourceLevels.ts` | Ngưỡng bình thường, cao, nguy hiểm của từng số đo |
| `ui/src/resourceLevels.test.ts` | Test các ngưỡng |
| `ui/src/resources.tsx` | Gắn bảng tài nguyên vào trang |
| `ui/src/theme.ts` | Chọn nền sáng hay tối theo cài đặt và hệ điều hành |
| `ui/src/App.tsx` | Khung ứng dụng: đổi màn, thư mục đang mở, cài đặt |
| `ui/src/app.css` | Kiểu của khung, Tổng quan và kết quả tìm |
| `ui/src/assets.d.ts` | Khai báo kiểu cho tệp CSS |
| `ui/src/core.ts` | Cửa duy nhất gọi lõi, kiểu dữ liệu của từng lệnh |
| `ui/src/format.ts` | Định dạng số, dung lượng, ngày giờ theo ngôn ngữ đang chọn |
| `ui/src/format.test.ts` | Test đơn vị bộ nhớ, tốc độ, phần trăm |
| `ui/src/language.ts` | Ngôn ngữ đang hiện, lấy câu theo khoá, số ít số nhiều, báo cho màn vẽ lại |
| `ui/src/language.test.ts` | Test mặc định tiếng Anh, đổi ngôn ngữ, hai bộ chữ cùng khoá, không có chữ tiếng Việt ngoài bộ chữ |
| `ui/src/locales/en.ts` | Chữ tiếng Anh, bản gốc của khoá |
| `ui/src/locales/vi.ts` | Chữ tiếng Việt |
| `ui/src/agentArguments.ts` | Tách tham số và `KEY=VALUE` gõ vào, gộp chip, tên các mức quyền |
| `ui/src/agentArguments.test.ts` | Test tách tham số, chip, ghi chú sandbox và biến môi trường |
| `ui/src/agentText.ts` | Tên phiên, nhãn và loại nhà cung cấp (mây hay tại máy), thời gian chạy, văn bản dán vào agent |
| `ui/src/agentText.test.ts` | Test tên, thời gian và văn bản dán |
| `ui/src/mcpServers.ts` | Kiểu, nhãn quyền và cách trích dẫn đường dẫn cho lệnh CLI của FLOW MCP, trạng thái server dùng chung |
| `ui/src/mcpServers.test.ts` | Kiểm lệnh cấp lại quyền, trạng thái, lý do và nơi nhận dữ liệu |
| `ui/src/branchTrail.ts` | Dòng nhánh, danh sách nhánh đã đổi, chế độ và tên gốc của diff |
| `ui/src/branchTrail.test.ts` | Test dòng nhánh, danh sách nhánh và chế độ diff |
| `ui/src/agentUsage.ts` | Gộp token theo giờ, ngày, agent, model, worktree và phiên; tình trạng ảnh chụp hạn mức |
| `ui/src/agentUsage.test.ts` | Test tổng các cột, so với khoảng trước, phần gộp và hạn mức cũ |
| `ui/src/ask.ts` | Khoá lịch sử theo thư mục và worktree, trạng thái một câu hỏi, tên bước, lý do loại ý và trần đã chạm |
| `ui/src/ask.test.ts` | Test bước, thời gian từng bước, dừng và sự kiện tới muộn |
| `ui/src/projectStatus.ts` | Câu chữ cho quyền MCP và trạng thái FLOW Harness của repo đang mở |
| `ui/src/projectStatus.test.ts` | Test từng mức quyền, không đọc được quyền và năm trạng thái Harness |
| `ui/src/modelState.ts` | Chữ, dấu và nhịp hỏi lại của trạng thái model |
| `ui/src/modelState.test.ts` | Test bốn trạng thái, lúc chưa hỏi xong và nhịp hỏi lại |
| `ui/src/pastSessions.ts` | Ghép phiên đang mở theo họ CLI và mã, nhóm phiên cũ theo ngày, lý do không tiếp tục được, tô chỗ khớp, ghép trang |
| `ui/src/pastSessions.test.ts` | Test ghép phiên đang mở, nhóm ngày, lý do khoá, đếm tệp bỏ qua, tô chỗ khớp, ghép trang |
| `ui/src/activity.ts` | Nhận biết phiên còn hoạt động, nhóm phiên theo trạng thái, chia tệp cho từng phiên và phần không gán |
| `ui/src/handoff.ts` | Chọn phiên nhận, ghép dữ liệu bàn giao và kiểm lại trước khi gửi |
| `ui/src/handoff.test.ts` | Kiểm nhánh, nơi nhận, nội dung và thay đổi khi đang xem trước |
| `ui/src/agentWorkflow.ts` | Phiên cần review, trạng thái nghiệm thu trong bộ nhớ, ghép ngữ cảnh, kiểm phím gửi và gửi yêu cầu vào đúng agent |
| `ui/src/agentWorkflow.test.ts` | Test phiên cần review và lý do, mất hiệu lực nghiệm thu, giới hạn ngữ cảnh và lỗi gửi terminal |
| `ui/src/contextFreshness.ts` | Đọc lại đoạn ngữ cảnh lúc bấm gửi: còn nguyên, bị dời dòng hoặc đã đổi |
| `ui/src/contextFreshness.test.ts` | Test đoạn còn nguyên, dời dòng, trùng nhiều chỗ, đổi nội dung và tệp không đọc được |
| `ui/src/contextOrigin.ts` | Ghi nhánh, commit và tệp có thay đổi chưa commit cho từng đoạn ngữ cảnh lấy từ tệp |
| `ui/src/contextOrigin.test.ts` | Test nhánh, commit, tệp sửa dở, danh sách bị cắt, thư mục không có Git và lỗi đọc Git |
| `ui/src/screens/StaleContexts.tsx` | Hiện bản đã chọn và bản hiện tại của đoạn đã đổi để người dùng chọn |
| `ui/src/screens/AttachSelection.tsx` | Nút giao việc kèm phần đang chọn trong terminal hoặc tệp |
| `ui/src/screens/agentWorkflowScreens.test.ts` | Test ký hiệu cần review ở thanh bên, chọn agent nhận và trạng thái của bảng giao việc |
| `ui/src/screens/RequestDocument.tsx` | Dựng nhiệm vụ bằng `Markdown.tsx` và giữ riêng mã nguồn, số dòng và phần loại ra |
| `ui/src/screens/AgentRequest.tsx` | Hai vùng soạn/ngữ cảnh và bản gửi, chọn phiên nhận, nhà cung cấp và gửi vào terminal agent |
| `ui/src/activity.test.ts` | Test nhóm phiên, nhãn ước đoán và số tệp không hiện |
| `ui/src/updates.ts` | Lịch kiểm khi mở và sau mỗi 24 giờ |
| `ui/src/updates.test.ts` | Đồng hồ giả kiểm lịch và huỷ lịch |
| `ui/src/inbox.ts` | Lọc và xếp mục hộp tin, tìm mục mới, tên worktree để hiện |
| `ui/src/inbox.test.ts` | Test lọc, mục mới, tên cây và cây đã tắt tiếng |
| `ui/src/interfaceStore.ts` | Đọc và lưu bố cục vào tệp cài đặt |
| `ui/src/interfaceStore.test.ts` | Test gộp lần lưu, bỏ giá trị mặc định và không ghi khi đọc hỏng |
| `ui/src/searchHits.ts` | Gom chỗ khớp theo worktree và tệp, cắt đoạn hiện |
| `ui/src/searchHits.test.ts` | Test gom và cắt đoạn |
| `ui/src/quickOpen.ts` | Tách chữ tìm và số dòng, xếp hạng dòng và nhóm của bảng Đi tới |
| `ui/src/quickOpen.test.ts` | Test số dòng, thứ tự khớp, số đếm và tệp đã có tab |
| `ui/src/fileLists.ts` | Danh sách tệp của các worktree đang cần, giữ trong bộ nhớ |
| `ui/src/fileLists.test.ts` | Test đọc lần lượt, bỏ kết quả cây cũ và giữ lỗi |
| `ui/src/workspaceLayout.ts` | Nhóm tab ở giữa: mở, đóng, chia, chuyển tab, tìm các tab theo phạm vi đóng |
| `ui/src/workspaceLayout.test.ts` | Test nhóm tab và phạm vi đóng |
| `ui/src/contextMenus.ts` | Mục menu tab, nhóm tab, worktree, phiên agent và tệp Git |
| `ui/src/contextMenus.test.ts` | Test mục menu và lý do mục bị vô hiệu |
| `ui/src/clipboard.ts` | Chép văn bản vào clipboard, báo lỗi nếu không chép được |
| `ui/src/upstream.ts` | Dấu của nhánh so với upstream trên dòng worktree |
| `ui/src/upstream.test.ts` | Test dấu lệch, `local`, `gone` và chỗ không hiện dấu |
| `ui/src/worktreeColors.ts` | Màu của từng worktree cho nhóm tab và cây |
| `ui/src/worktreeColors.test.ts` | Test màu worktree |
| `ui/src/workspaceState.ts` | Trạng thái Workspace của một thư mục, chuyển terminal giữa hai vùng |
| `ui/src/workspaceState.test.ts` | Test trạng thái Workspace |
| `ui/src/review.ts` | Cụm thay đổi, vị trí nhận xét, văn bản yêu cầu gửi agent |
| `ui/src/review.test.ts` | Test vị trí nhận xét, đi qua thay đổi và văn bản yêu cầu |
| `ui/src/reviewNotes.ts` | Lưu, xoá, hoàn tác nhận xét |
| `ui/src/reviewNotes.test.ts` | Test lưu, xoá, hoàn tác nhận xét |
| `ui/src/terminalLayout.ts` | Tab và cây chia ô của khung Terminal |
| `ui/src/terminalLayout.test.ts` | Test mở, chia, đóng và chọn ô |
| `ui/src/terminalInput.ts` | Gửi phím theo đúng thứ tự gõ, chọn phím mở lại terminal |
| `ui/src/terminalInput.test.ts` | Test thứ tự gửi phím và phím mở lại |
| `ui/src/frozenPrototype.test.ts` | Test xterm nạp được khi `Object.prototype` bị khoá |
| `ui/src/terminalText.ts` | Tên tab, dòng báo thoát, dòng lỗi và cỡ đầu ra bị bỏ |
| `ui/src/terminalText.test.ts` | Test tên trùng, mã thoát và mã điều khiển trong lỗi |
| `ui/src/screens/TerminalPanel.tsx` | Tab, chia ô và thanh công cụ terminal, đặt được ở bất kỳ đâu |
| `ui/src/screens/TerminalDock.tsx` | Khung đáy chứa `TerminalPanel`: phóng to, gập, kéo cỡ |
| `ui/src/screens/TerminalPane.tsx` | Một ô terminal |
| `ui/src/screens/TerminalOmitted.tsx` | Nhãn phần đầu ra bị bỏ |
| `ui/src/screens/focusTab.ts` | Đưa con trỏ vào terminal hoặc tab đang xem sau khi đóng hộp |
| `ui/src/screens/radioKeys.ts` | Phím mũi tên trong nhóm chọn một agent |
| `ui/src/screens/useDismiss.ts` | Đóng bảng nổi bằng `Esc` hoặc bấm ra ngoài, chọn hướng mở |
| `ui/src/screens/terminalSession.ts` | Nối một xterm với một phiên trong lõi |
| `ui/src/screens/useTerminals.ts` | Các phiên đang mở và thao tác trên chúng |
| `ui/src/screens/terminal.css` | Kiểu của khung Terminal |
| `ui/src/screens/Overview.tsx` | Số đếm của lần đọc repo gần nhất trong Tổng quan |
| `ui/src/screens/AgentUsage.tsx` | Thống kê agent trong Tổng quan |
| `ui/src/screens/agent-usage.css` | Kiểu của thống kê agent, biểu đồ token và số lăn |
| `ui/src/changeWatch.ts` | Theo dõi mã thay đổi của cây đang hiện, các khung cùng cây dùng chung một lượt |
| `ui/src/changeWatch.test.ts` | Test dùng chung lượt theo dõi, chỉ báo khi mã đổi và dừng khi không còn khung nào |
| `ui/src/sessionDiff.ts` | Chọn nguồn đã xác minh theo tab và kho |
| `ui/src/sessionDiff.test.ts` | Thử đổi tab, cách ly kho và phiên PTY |
| `ui/src/screens/SessionChanges.tsx` | Khung Theo phiên và Cả cây, mỗi phiên một ô commit và danh sách tệp |
| `ui/src/screens/SessionFiles.tsx` | Danh sách tệp của một phiên theo nhánh cùng thao tác từng tệp, dùng ở khung bên và hộp Git |
| `ui/src/screens/GitDialog.tsx` | Hộp Git: chọn phạm vi từng agent hoặc cả cây, pull, push, lịch sử |
| `ui/src/screens/sessionChanges.css` | Trình bày từng nguồn và dòng thay đổi |
| `ui/src/screens/SessionDiff.tsx` | Phạm vi một phiên trong hộp Git: diff có ngữ cảnh và tác giả từng dòng |
| `ui/src/screens/gitDialog.css` | Bố cục hộp Git, đầu tệp và dấu tác giả |
| `ui/src/diffAuthors.ts` | Ghép dòng trong nhật ký của các phiên vào diff Git và chia bước nhảy |
| `ui/src/diffAuthors.test.ts` | Test ghép tác giả, dòng chưa rõ nguồn và bước nhảy |
| `ui/src/localChanges.ts` | Danh sách đã stage và chưa stage, chọn dòng và phần của một agent |
| `ui/src/localChanges.test.ts` | Test chọn dòng, phần của agent và lý do chưa commit được |
| `ui/src/conflicts.ts` | Nội dung Result theo bên đã chọn, tiêu đề và yêu cầu giao cho agent |
| `ui/src/conflicts.test.ts` | Test Result, điều kiện resolve, tiêu đề và yêu cầu giao cho agent |
| `ui/src/gitBranches.ts` | Lọc nhánh cho đổi nhánh, merge, rebase và tên nơi nhận của remote |
| `ui/src/gitBranches.test.ts` | Test lọc nhánh, tạo nhánh mới và tên nơi nhận |
| `ui/src/expandDiff.ts` | Chèn dòng đang ẩn vào diff, gộp khối và đối chiếu với bản tệp |
| `ui/src/expandDiff.test.ts` | Test mở lên, mở xuống, gộp khối, cuối tệp và tệp đã đổi |
| `ui/src/diffKinds.ts` | Nhận ra ảnh và con trỏ submodule trong diff |
| `ui/src/diffKinds.test.ts` | Test nhận ảnh theo đuôi và lý do, con trỏ submodule |
| `ui/src/screens/ImageDiff.tsx` | Vẽ ảnh trước và sau lên canvas, nêu kích thước hoặc lý do không vẽ được |
| `ui/src/screens/imageDiff.css` | Trình bày ảnh trước và sau |
| `ui/src/screens/useExpansions.ts` | Đọc bản tệp và nhớ phần đã mở của từng diff |
| `ui/src/screens/useHiddenFiles.ts` | Tải diff của tệp bị ẩn khi người dùng mở, ghép vào báo cáo |
| `ui/src/omitted.ts` | Nhãn, lý do và cách mở diff của tệp bị ẩn |
| `ui/src/omitted.test.ts` | Test nhãn, trạng thái Git và số dòng của tệp bị ẩn diff |
| `ui/src/pullRequest.ts` | Điều kiện tạo và merge PR, thứ tự check, nội dung nháp |
| `ui/src/pullRequest.test.ts` | Test điều kiện chặn, cảnh báo trước khi merge và nội dung nháp |
| `ui/src/polling.ts` | Hỏi lại theo nhịp khi trang đang hiện, ngừng khi trang bị che; mỗi lúc chỉ một lượt đọc và báo khi trả lời trễ; đồng hồ của trang |
| `ui/src/polling.test.ts` | Kiểm ngừng khi bị che, hỏi lại khi hiện, không hỏi chồng, lỗi và câu trả lời muộn |
| `ui/src/pullWatch.ts` | Lịch tự đọc PR và CI dùng chung: giãn nhịp, chờ khi cửa sổ ẩn, bỏ câu trả lời cũ |
| `ui/src/pullWatch.test.ts` | Đồng hồ giả kiểm nhịp đọc, cửa sổ ẩn, lỗi, công tắc và lô commit |
| `ui/src/screens/PullDialog.tsx` | Hộp PR: tạo, check, merge |
| `ui/src/screens/pullDialog.css` | Trình bày hộp PR |
| `ui/src/checkLog.ts` | Job nào có log, chữ của từng dòng, chỗ lỗi cuối, bản chép và đoạn giao cho agent |
| `ui/src/checkLog.test.ts` | Test cho log của check |
| `ui/src/screens/CheckLog.tsx` | Log của một job trong hộp PR |
| `ui/src/screens/checkLog.css` | Trình bày log của job |
| `ui/src/screens/PullTalk.tsx` | Dòng thời gian của PR: mô tả, bình luận, review và nhận xét trên mã |
| `ui/src/screens/pullTalk.css` | Trình bày dòng thời gian của PR |
| `ui/src/screens/fileIconColors.test.ts` | Icon tệp và chữ trạng thái cùng trạng thái, cùng một quy tắc màu |
| `ui/src/screens/pullTalk.test.ts` | Dựng tĩnh từng loại mục, chuỗi nhận xét, mã bị che và Markdown không thành HTML |
| `ui/src/screens/Markdown.tsx` | Dựng token Markdown của marked bằng React, không chèn HTML |
| `ui/src/screens/PullParts.tsx` | Biểu tượng PR, ký hiệu check, số đã đạt và dòng PR dưới tên nhánh |
| `ui/src/screens/usePullWatch.ts` | Nối lịch tự đọc với cây và lịch sử đang xem |
| `ui/src/commitGraph.ts` | Xếp làn cho sơ đồ nhánh từ danh sách commit |
| `ui/src/commitGraph.test.ts` | Test làn của lịch sử thẳng, merge và nhánh chưa gộp |
| `ui/src/screens/BlameColumn.tsx` | Cột blame trong tab tệp và mở lịch sử ở đúng commit |
| `ui/src/screens/HistoryDialog.tsx` | Hộp lịch sử: sơ đồ nhánh, diff từng commit, cherry-pick, revert |
| `ui/src/screens/historyDialog.css` | Trình bày hộp lịch sử |
| `ui/src/screens/BranchPicker.tsx` | Ô tìm nhánh và ô đặt tên stash |
| `ui/src/partlyDone.ts` | Ghi nhận phần đã xong khi lõi trả `partly_done` |
| `ui/src/partlyDone.test.ts` | Test việc xong một phần không bị coi là chưa làm |
| `ui/src/screens/useLocalChanges.ts` | Đọc và ghi thay đổi chưa commit, nhớ nội dung commit và lần bỏ theo cây |
| `ui/src/screens/GitHead.tsx` | Ô commit, đổi nhánh, việc Git khác, merge dở, secret, xung đột và hoàn tác |
| `ui/src/screens/gitHead.test.ts` | Test phần đầu bảng nêu khi tệp còn đang đổi |
| `ui/src/screens/LocalChanges.tsx` | Danh sách đã stage, chưa stage và stash |
| `ui/src/screens/Question.tsx` | Nút xác nhận tại chỗ cho việc bỏ, xoá hoặc huỷ |
| `ui/src/screens/localChanges.css` | Trình bày ô commit và hai danh sách |
| `ui/src/screens/Credit.tsx` | Agent của một commit, dùng chung cho Lịch sử và Outgoing |
| `ui/src/screens/Outgoing.tsx` | Danh sách commit sắp push kèm agent |
| `ui/src/screens/outgoing.css` | Trình bày Outgoing |
| `ui/src/screens/Agents.tsx` | Biểu tượng và mã phiên của agent cạnh commit hoặc bên conflict |
| `ui/src/screens/ConflictView.tsx` | Phạm vi Conflict trong hộp Git: Current, Incoming và Result từng khối |
| `ui/src/screens/conflictView.css` | Trình bày phạm vi Conflict |
| `ui/src/screens/ChangeDiff.tsx` | Phạm vi cả cây trong hộp Git: stage hoặc bỏ theo tệp, khối, dòng |
| `ui/src/screens/ownChanges.ts` | Đọc nhật ký các phiên, chọn dòng chưa stage của một phiên và nêu phần đã stage của người khác |
| `ui/src/screens/useFileMenu.tsx` | Menu chuột phải của tệp Git và nơi các mục mở tới |
| `ui/src/screens/useOwnCommit.ts` | Commit đúng phần đã xác minh của một phiên trong một bước |
| `ui/src/screens/Workspace.tsx` | Màn Workspace: ghép các vùng, giữ tab, cây đang chọn và nhận xét |
| `ui/src/screens/WorkspaceSearch.tsx` | Giữ trạng thái tìm mã ngoài Workspace; chỉ khung tìm và tệp đang mở chạy lại khi gõ |
| `ui/src/screens/WorkspaceAsk.tsx` | Giữ trạng thái hỏi mã ngoài Workspace; chỉ khung hỏi chạy lại khi gõ |
| `ui/src/screens/RightPanel.tsx` | Khung bên phải: độ rộng, đóng mở, biểu tượng và lỗi hiển thị riêng |
| `ui/src/screens/workspaceTabs.tsx` | Tên, biểu tượng và chú thích của từng loại tab |
| `ui/src/screens/worktreeLookup.ts` | Tra cây, nhánh và trạng thái theo mã cây hoặc đường dẫn |
| `ui/src/screens/useWorkspaceCommands.tsx` | Lệnh của Workspace trong bảng lệnh và phím tắt của chúng |
| `ui/src/screens/useWorkspaceMenus.tsx` | Menu chuột phải của tab, nhóm tab, worktree và phiên |
| `ui/src/screens/useWorkspaceSync.ts` | Đọc lại cây và tệp khi phiên, nhánh hoặc cửa sổ đổi; ghép tab với phiên còn sống |
| `ui/src/screens/useBottomDock.ts` | Mở, gập và chuyển terminal giữa khung dưới và vùng giữa |
| `ui/src/screens/useAgentRequest.ts` | Yêu cầu đang soạn cho agent và việc gửi nó |
| `ui/src/screens/TabGroups.tsx` | Nhóm tab giữa, kéo thả, menu tab và menu nhóm |
| `ui/src/screens/QuickOpen.tsx` | Bảng Đi tới: tab, worktree, repo, tệp và chức năng |
| `ui/src/screens/useFileLists.ts` | Nối danh sách tệp với bảng Đi tới đang mở |
| `ui/src/screens/quick-open.css` | Kiểu của bảng Đi tới |
| `ui/src/screens/SideBars.tsx` | Thanh icon bên trái để đổi màn và thanh icon của khung phải |
| `ui/src/screens/WorktreeTree.tsx` | Cây repo, worktree và phiên agent |
| `ui/preview/fake/plain-folder.ts` | Dữ liệu giả cho thư mục thường trong bản xem trước |
| `ui/src/agentPlace.ts` | Chọn kế hoạch chạy agent theo loại cây |
| `ui/src/agentPlace.test.ts` | Test kế hoạch chạy agent theo loại cây |
| `ui/src/folderChanges.ts` | Ghép tên agent với danh sách tệp đổi của thư mục |
| `ui/src/folderChanges.test.ts` | Test danh sách tệp đổi của thư mục |
| `ui/src/screens/FolderChanges.tsx` | Danh sách tệp đổi trong thư mục thường |
| `ui/src/screens/ActivityList.tsx` | Nút đổi Worktree, Agent và Lịch sử ở thanh bên, danh sách Hoạt động |
| `ui/src/screens/activity.css` | Kiểu của danh sách Hoạt động |
| `ui/src/screens/Inbox.tsx` | Chuông, bảng Hộp tin và thông báo nổi trong cửa sổ |
| `ui/src/screens/UpdateSettings.tsx` | Công tắc, kiểm ngay, kết quả và tuổi lần kiểm bản mới |
| `ui/src/screens/PullWatchSettings.tsx` | Công tắc tự đọc PR và CI |
| `ui/src/screens/ConnectionSettings.tsx` | Công tắc đo kết nối internet |
| `ui/src/screens/InboxSettings.tsx` | Nhóm Thông báo trong Cài đặt |
| `ui/src/screens/useInbox.ts` | Nhận hộp tin qua kênh, giữ thông báo nổi, đánh dấu đã đọc |
| `ui/src/screens/inbox.css` | Kiểu của hộp tin và thông báo nổi |
| `ui/src/screens/HistoryList.tsx` | Danh sách Lịch sử: tìm phiên cũ, hiện trạng thái phiên còn mở, nhóm theo ngày, nguồn và tệp bị bỏ qua |
| `ui/src/screens/HistoryTab.tsx` | Tab phiên cũ chỉ đọc, xem lượt trước, Mở phiên hoặc Tiếp tục |
| `ui/src/screens/history.css` | Kiểu của Lịch sử và tab phiên cũ |
| `ui/src/screens/worktrees.ts` | Tên, mã và nhánh của worktree để hiện |
| `ui/src/screens/NewAgent.tsx` | Bảng tạo phiên: worktree mới hoặc chạy tại đây; giữ trong viewport, cuộn và trả focus khi đóng |
| `ui/src/screens/AgentSettings.tsx` | Dòng agent và quyền chung trong Cài đặt |
| `ui/src/screens/AgentTracking.tsx` | Hàng nêu phiên chưa được theo dõi, nút cài hook hoặc mở phiên mới |
| `ui/src/agentHooks.ts` | Đọc và đổi hook, dùng chung cho Cài đặt và Theo phiên |
| `ui/src/screens/ClosedPathSettings.tsx` | Xem, thêm và mở nơi agent không đọc được |
| `ui/src/screens/AgentHookSettings.tsx` | Bật tắt hook trạng thái cho từng agent |
| `ui/src/screens/agent-hooks.css` | Kiểu biểu tượng câu hỏi và viền trạng thái đoán |
| `ui/src/agentHookState.ts` | Gắn nguồn, lý do và câu hỏi vào trạng thái phiên agent |
| `ui/src/agentHookState.test.ts` | Kiểm tra cách gắn nguồn và câu hỏi hook vào phiên |
| `ui/src/screens/worktree-setup.css` | Kiểu cho công tắc setup, chip lệnh worktree và hộp archive lỗi |
| `ui/src/screens/CommandTab.tsx` | Tab terminal của lệnh setup hoặc archive, có nút dừng |
| `ui/src/worktreeCommands.ts` | Tên, trạng thái và nơi hiện của lệnh worktree trong một phiên |
| `ui/src/worktreeCommands.test.ts` | Kiểm tra trạng thái lệnh worktree và so sánh phiên |
| `ui/preview/fake/worktree-setup.ts` | Lệnh worktree giả cho bản xem thử |
| `ui/src/screens/HandoffPanel.tsx` | Khung đọc checkpoint trong phiên và biên nhận gửi |
| `ui/src/screens/handoff-panel.css` | Bố cục khung bàn giao |
| `ui/src/screens/HandoffRelay.tsx` | Nơi nhận, nhà cung cấp và hiệu ứng chuyển giao |
| `ui/src/screens/handoff-relay.css` | Đường nối từ phiên giữ việc tới phiên nhận |
| `ui/src/screens/AgentTab.tsx` | Tab phiên agent: đầu ra, dừng, đóng, xoá worktree |
| `ui/src/screens/AgentParts.tsx` | Trạng thái, thời gian chạy và dòng nhánh của phiên |
| `ui/src/screens/useAgents.ts` | Đọc agent, phiên và thư mục worktree |
| `ui/src/screens/TabGroups.tsx` | Nhóm tab: chọn, kéo, chia |
| `ui/src/screens/PaneGrid.tsx` | Lưới ô chia được, dùng cho nhóm tab và terminal |
| `ui/src/screens/DiffTab.tsx` | Tab diff gộp của một worktree |
| `ui/src/screens/FileTab.tsx` | Tab cả tệp, đi qua từng chỗ khớp |
| `ui/src/screens/CentreTerminal.tsx` | Tab terminal ở giữa |
| `ui/src/screens/OutputMirror.tsx` | Xem đầu ra agent ở khung dưới, chỉ đọc |
| `ui/src/screens/FilesPanel.tsx` | Khung Tệp: cây thư mục kèm chữ trạng thái git |
| `ui/src/screens/SearchPanel.tsx` | Khung Tìm mã |
| `ui/src/screens/AskPanel.tsx` | Khung Hỏi mã |
| `ui/src/screens/ask.css` | Kiểu của khung Hỏi mã |
| `ui/src/screens/CommentsPanel.tsx` | Khung Nhận xét: chép hoặc gửi cho agent |
| `ui/src/screens/skipLabels.ts` | Tên của lý do bỏ qua |
| `ui/src/screens/useCodeSearch.ts` | Câu tìm, phạm vi và chỗ khớp đang đứng |
| `ui/src/screens/useAsk.ts` | Câu hỏi và bản nháp theo thư mục và worktree. Chỉ một lượt chạy trong Desk, chỉ cây đang hỏi được dừng lượt đó |
| `ui/src/screens/useInterface.ts` | Nối một phần bố cục với tệp cài đặt |
| `ui/src/screens/useNarrow.ts` | Nhận biết cửa sổ hẹp |
| `ui/src/screens/useStable.ts` | Giữ một hàm không đổi giữa các lần vẽ |
| `ui/src/screens/workspace.css` | Kiểu của Workspace |
| `ui/src/screens/useSearch.ts` | Gọi lệnh tìm, lật trang, bỏ kết quả cũ |
| `ui/src/screens/useFile.ts` | Đọc tệp đang xem |
| `ui/src/screens/useStepKeys.ts` | Phím đi tới chỗ trước và chỗ sau |
| `ui/src/screens/ReviewContext.tsx` | Trạng thái soát diff dùng chung cho các panel: worktree, diff, dòng đang chọn |
| `ui/src/screens/ReviewFilesPanel.tsx` | Panel chọn worktree và danh sách tệp, đặt được ở bất kỳ đâu |
| `ui/src/screens/DiffPanel.tsx` | Panel diff và nhận xét, đặt được ở bất kỳ đâu |
| `ui/src/screens/ReviewFiles.tsx` | Danh sách tệp thay đổi và tệp không hiện |
| `ui/src/screens/ReviewComments.tsx` | Ô viết và thẻ nhận xét dưới dòng |
| `ui/src/screens/reviewFile.ts` | Đổi tệp diff của lõi thành dòng để vẽ và số đếm |
| `ui/src/screens/useReview.ts` | Đọc danh sách worktree và diff |
| `ui/src/screens/useReviewNotes.ts` | Giữ nhận xét trong bộ nhớ của phiên Desk |
| `ui/src/screens/review.css` | Kiểu của Soát diff |
| `ui/src/screens/ResourcePanel.tsx` | Bảng tài nguyên của thanh menu: CPU, RAM, Mạng |
| `ui/src/screens/ResourceDetails.tsx` | Nội dung từng chỉ số, dùng chung cho hai bảng |
| `ui/src/screens/ResourceStrip.tsx` | Dải đo ở thanh trạng thái và thẻ của từng chỉ số |
| `ui/src/screens/resourceScreens.test.ts` | Test dải đo và chi tiết chỉ số |
| `ui/src/screens/useProjectStatus.ts` | Hỏi lại quyền MCP và trạng thái Harness của thư mục đang mở |
| `ui/src/screens/useResources.ts` | Hỏi lại số đo, danh sách ứng dụng và trạng thái model theo nhịp |
| `ui/src/screens/resource-panel.css` | Kiểu của bảng tài nguyên và dải đo |
| `ui/src/screens/RenderBoundary.tsx` | Khoanh lỗi dựng màn vào đúng panel, tab, hộp thoại hoặc cửa sổ và hiện nguyên nhân đã che secret |
| `ui/src/screens/renderBoundary.test.ts` | Test panel hỏng không kéo đổ phần còn lại, thử lại và lỗi toàn cửa sổ |
| `ui/src/screens/render-failure.css` | Kiểu của thông báo lỗi dựng màn |
| `ui/src/screens/fakeDom.ts` | DOM giả đủ để React dựng và bấm nút trong test |
| `ui/src/thrownText.ts` | Đổi giá trị bị ném thành câu đọc được |
| `ui/src/screens/FailureNotice.tsx` | Lỗi của lõi kèm lời giải thích |
| `ui/src/screens/SettingsPage.tsx` | Màn Cài đặt |
| `ui/src/screens/settingsCatalog.ts` | Danh sách module và mục cài đặt |
| `ui/src/screens/settingsCatalog.test.ts` | Test mọi mục có nơi dùng, giá trị lưu ngoài khoảng bị từ chối và khoảng khớp với lõi |
| `ui/src/screens/settingsLanguage.test.ts` | Test mục Ngôn ngữ: mặc định, cách lưu, tìm bằng hai thứ tiếng |
| `ui/src/screens/settings.css` | Kiểu của Cài đặt |
| `ui/src/screens/McpSettings.tsx` | Mục MCP trong Cài đặt, quyền chỉ đọc của FLOW MCP, sao chép lệnh CLI, danh sách và chi tiết server |
| `ui/src/screens/mcp-settings.css` | Kiểu của mục MCP |
| `ui/src/screens/AppStatus.tsx` | Nội dung thanh trạng thái |
| `ui/src/screens/ModelMark.tsx` | Icon và màu của từng trạng thái model |
| `ui/src/screens/status-bar.css` | Kiểu của thanh trạng thái |
| `ui/src/kit/index.ts` | Các thành phần được dùng từ ngoài |
| `ui/src/kit/types.ts` | Kiểu dữ liệu dùng chung |
| `ui/src/kit/fold.ts` | Bỏ dấu và chữ hoa để so khớp |
| `ui/src/kit/classes.ts` | Ghép tên lớp CSS, giới hạn số |
| `ui/src/kit/tokens.css` | Màu, bóng, khoảng cách, thời gian |
| `ui/src/kit/kit.css` | Kiểu của các thành phần |
| `ui/src/kit/fonts.css` | Khai báo font |
| `ui/src/kit/icons.tsx` | Icon |
| `ui/src/kit/fileTypes.ts` | Chọn hình theo tên tệp, đuôi dài nhất rồi đầu tên |
| `ui/src/kit/seti/icons.json` | Đường nét một màu và bảng tên tệp, do `ui/setiIcons.mjs` tạo |
| `ui/src/kit/seti/LICENSE.txt` | Giấy phép MIT của Seti UI |
| `ui/src/fileTypeIcon.test.ts` | Chọn hình đúng loại, tên lạ giữ hình chung, mọi hình hợp lệ và không có màu riêng |
| `ui/src/kit/brands.ts` | Kho logo thương hiệu: hình, màu, nguồn, giấy phép |
| `ui/src/kit/brands.test.ts` | Test nguồn, hình trung tính, màu và cỡ của logo |
| `ui/src/kit/BrandIcon.tsx` | Logo của một hãng hoặc một agent, agent chưa rõ thì hình trung tính |
| `ui/src/kit/AppShell.tsx` | Khung có thanh bên |
| `ui/src/kit/AttentionCard.tsx` | Việc cần quyết |
| `ui/src/kit/Button.tsx` | Nút |
| `ui/src/kit/Citation.tsx` | Trích dẫn `tệp:dòng` |
| `ui/src/kit/CodeView.tsx` | Đoạn mã, dòng bị che, diff |
| `ui/src/kit/DiffView.tsx` | Diff của một tệp, một cột hoặc hai bên, chọn dòng |
| `ui/src/kit/diffRows.ts` | Ghép dòng hai bên, tìm phần chữ đổi trong dòng |
| `ui/src/kit/diffRows.test.ts` | Test ghép dòng và phần chữ đổi |
| `ui/src/kit/MenuButton.tsx` | Nút mở menu |
| `ui/src/kit/MenuList.tsx` | Danh sách menu nổi có điều khiển bàn phím |
| `ui/src/kit/ContextMenu.tsx` | Menu chuột phải, định vị trong cửa sổ và đóng theo vòng đời |
| `ui/src/kit/CommandLine.tsx` | Lệnh để chép |
| `ui/src/kit/ContextStrip.tsx` | Dải ngữ cảnh |
| `ui/src/kit/DataRow.tsx` | Hàng nhãn và giá trị |
| `ui/src/kit/FlowMark.tsx` | Dấu ba thanh |
| `ui/src/kit/HitList.tsx` | Danh sách kết quả kèm điểm |
| `ui/src/kit/InputBar.tsx` | Ô hỏi |
| `ui/src/kit/Kbd.tsx` | Phím |
| `ui/src/kit/MeasureRow.tsx` | Số đo so với ngưỡng |
| `ui/src/kit/PageHeader.tsx` | Đường dẫn và tiêu đề màn |
| `ui/src/kit/ScopePicker.tsx` | Phạm vi tìm |
| `ui/src/kit/SearchField.tsx` | Ô tìm |
| `ui/src/kit/SegmentedControl.tsx` | Cụm chuyển |
| `ui/src/kit/Separator.tsx` | Vạch kéo |
| `ui/src/kit/Settings.tsx` | Hàng cài đặt và điều khiển |
| `ui/src/kit/Sidebar.tsx` | Thanh bên |
| `ui/src/kit/SplitPane.tsx` | Hai cột kéo và đảo được |
| `ui/src/kit/StatusBar.tsx` | Thanh trạng thái |
| `ui/src/kit/StatusIcon.tsx` | Icon trạng thái |
| `ui/src/kit/StepList.tsx` | Danh sách bước |
| `ui/src/kit/Tag.tsx` | Nhãn trạng thái |
| `ui/src/kit/Tooltip.tsx` | Chú giải khi rê chuột |
| `ui/src/kit/TrendChart.tsx` | Biểu đồ miền theo thời gian, rê để xem từng mẫu |
| `ui/src/kit/LiveChart.tsx` | Biểu đồ trôi theo thời gian thật và biểu đồ nhỏ |
| `ui/src/kit/live.ts` | Đường vẽ, chỗ đứt và quãng trôi của biểu đồ sống |
| `ui/src/kit/live.test.ts` | Test biểu đồ sống |
| `ui/src/kit/motion.ts` | Nhận biết giảm chuyển động và trượt hàng khi đổi thứ tự |
| `ui/src/kit/UsageChart.tsx` | Biểu đồ theo cột thời gian, ba kiểu chấm, cột khối và đường |
| `ui/src/kit/RollingNumber.tsx` | Số lăn từng chữ số khi đổi giá trị |
| `ui/src/kit/trend.ts` | Toạ độ và đường vẽ của biểu đồ |
| `ui/src/kit/trend.test.ts` | Test chỗ thiếu số đo và vị trí rê chuột |
| `ui/src/kit/notices.tsx` | Báo việc, trạng thái trống, lỗi |
| `ui/src/kit/useDrag.ts` | Kéo bằng con trỏ |
| `ui/src/kit/useMorph.ts` | Bảng giãn ra tại chỗ |
| `ui/src/kit/fonts/plus-jakarta-sans-latin-wght-normal.woff2` | Chữ giao diện, Latin |
| `ui/src/kit/fonts/plus-jakarta-sans-latin-ext-wght-normal.woff2` | Chữ giao diện, Latin mở rộng |
| `ui/src/kit/fonts/plus-jakarta-sans-vietnamese-wght-normal.woff2` | Chữ giao diện, tiếng Việt |
| `ui/src/kit/fonts/plus-jakarta-sans-OFL.txt` | Giấy phép Plus Jakarta Sans |
| `ui/src/kit/fonts/jetbrains-mono-latin-wght-normal.woff2` | Chữ mã, Latin |
| `ui/src/kit/fonts/jetbrains-mono-latin-ext-wght-normal.woff2` | Chữ mã, Latin mở rộng |
| `ui/src/kit/fonts/jetbrains-mono-vietnamese-wght-normal.woff2` | Chữ mã, tiếng Việt |
| `ui/src/kit/fonts/jetbrains-mono-OFL.txt` | Giấy phép JetBrains Mono |

## Bộ đo

| Tệp | Nội dung |
|---|---|
| `evals/ask.json` | 30 câu hỏi cho `ask`, gồm cả câu không có đáp án |
| `evals/search-2026-12-31.json` | 40 câu tìm tệp đã dùng để kiểm lại cổng M3; từ nay là dữ liệu phát triển |

## Tài liệu

| Tệp | Nội dung |
|---|---|
| `docs/README.md` | Mục lục và cách đọc |
| `docs/product/overview.md` | FLOW là gì, phạm vi |
| `docs/product/roadmap.md` | Các mốc và cổng đo |
| `docs/product/release.md` | Phạm vi phát hành, danh sách kiểm tra và điều còn mở |
| `docs/product/contributors.md` | Kế hoạch thu hút người đóng góp |
| `docs/product/design.md` | Bố cục, thao tác, màu, chữ, chuyển động |
| `docs/product/agent-workbench-acceptance.md` | Nguồn tham khảo, ảnh và cách nghiệm thu bản thử tạo phiên/giao việc |
| `docs/product/dictionary.md` | Thuật ngữ và các trường dữ liệu |
| `docs/requirements/registry.yaml` | Sổ yêu cầu |
| `docs/architecture/overview.md` | Các phần và bất biến |
| `docs/architecture/state.md` | Trạng thái dùng chung, tệp giữ và lúc mất |
| `docs/architecture/acceptance.md` | Ma trận bằng chứng để nghiệm thu kiến trúc trên một commit |
| `docs/architecture/measurements.md` | Số đo và lần thử với agent thật, kèm ngày và điều kiện |
| `docs/architecture/structure.md` | Tệp này |
| `docs/architecture/output-contract.md` | Chuẩn response, phân trang, metadata, lỗi, log |
| `docs/architecture/security.md` | Ranh giới tin cậy và giới hạn an toàn |
| `docs/schemas/ask.json` | Schema của `ask --json` |
| `docs/schemas/bench.json` | Schema của `bench --json` |
| `docs/schemas/branch-diff.json` | Schema diff lõi có nhãn `since_start`, `against_base` hoặc `uncommitted` |
| `docs/schemas/branch-poll.json` | Schema trạng thái poll của worktree |
| `docs/schemas/branch-start.json` | Schema điểm xuất phát của worktree |
| `docs/schemas/branch-trail.json` | Schema lịch sử nhánh của worktree |
| `docs/schemas/context.json` | Schema của `context --json` |
| `docs/schemas/doctor.json` | Schema của `doctor --json` |
| `docs/schemas/diff.json` | Schema của `diff --json` |
| `docs/schemas/repos.json` | Schema của `repos --json` |
| `docs/schemas/search.json` | Schema của `search --json` |
| `docs/schemas/find.json` | Schema của `find --json` |
| `docs/schemas/error.json` | Schema của mọi lỗi |
| `docs/schemas/settings.json` | Schema của tệp cài đặt Desk, sinh từ `AgentSettings` |
| `docs/decisions/README.md` | Sổ quyết định |
| `docs/decisions/ADR-*.md` | Mỗi quyết định một tệp |
| `docs/sources/2026-12-23-chatgpt.md` | Tóm tắt trao đổi gốc |

## GitHub

| Tệp | Việc |
|---|---|
| `.github/workflows/ci.yml` | Kiểm lõi trên macOS và Ubuntu, kiểm Desk và giao diện trên macOS |
| `.github/pull_request_template.md` | Mẫu PR |
| `.github/review/agent-workbench-*.png` | Ảnh giao diện agent bằng dữ liệu mẫu; phiên bản và điều kiện chụp nằm trong tài liệu nghiệm thu |
| `.github/review/agent-workbench-01-launcher-1024-light.png` | Ảnh nghiệm thu bước 1 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-01-launcher-1340-dark.png` | Ảnh nghiệm thu bước 1 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-02-launcher-400-light.png` | Ảnh nghiệm thu bước 2 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-03-request-empty-1340-dark.png` | Ảnh nghiệm thu bước 3 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-04-request-ready-1024-dark.png` | Ảnh nghiệm thu bước 4 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-04-request-ready-1024-light.png` | Ảnh nghiệm thu bước 4 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-04-request-ready-1340-dark.png` | Ảnh nghiệm thu bước 4 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-04-request-ready-1340-light.png` | Ảnh nghiệm thu bước 4 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-05-request-error-1024-dark.png` | Ảnh nghiệm thu bước 5 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-06-request-sending-1024-dark.png` | Ảnh nghiệm thu bước 6 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-07-request-sent-1024-dark.png` | Ảnh nghiệm thu bước 7 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-08-request-blocked-1024-dark.png` | Ảnh nghiệm thu bước 8 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-09-request-context-1024-dark.png` | Ảnh nghiệm thu bước 9 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-10-handoff-1024-dark.png` | Ảnh nghiệm thu bước 10 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-11-request-620-dark.png` | Ảnh nghiệm thu bước 11 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-12-request-no-agent-1024-dark.png` | Ảnh nghiệm thu bước 12 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-13-launcher-codex-1024-dark.png` | Ảnh nghiệm thu bước 13 của bảng tạo phiên và giao việc |
| `.github/review/agent-workbench-14-launcher-setup.png` | Ảnh chú thích tệp chép và dùng chung trên bảng tạo phiên r3.1 |
| `.github/ISSUE_TEMPLATE/bug_report.yml` | Mẫu báo lỗi |
| `.github/ISSUE_TEMPLATE/feature_request.yml` | Mẫu đề xuất tính năng |
| `.github/ISSUE_TEMPLATE/review_finding.yml` | Mẫu cho phát hiện do công cụ AI soát mã |
| `.github/ISSUE_TEMPLATE/config.yml` | Dẫn câu hỏi sang Discussions, báo lỗ hổng sang kênh riêng |
| `.github/scripts/acceptance.mjs` | Chạy phép kiểm, đọc CI và in bảng điểm nghiệm thu kiến trúc của một commit |
| `.github/scripts/acceptance_rules.mjs` | Quy tắc đọc ma trận, loại bản ghi sai commit và kết luận đủ hay thiếu |
| `.github/scripts/acceptance_rules.test.mjs` | Test quy tắc nghiệm thu, đọc ma trận thật |
| `.github/scripts/desk_budget.mjs` | Đo chi phí Git, cache cấu hình và dò tệp đang mở rồi so với mốc; `save` ghi mốc mới |
| `.github/scripts/desk_budget.json` | Mốc số đo và chip của máy đã đo |
| `.github/scripts/desk_budget.test.mjs` | Test đọc số đo và phát hiện tăng quá 10% |
| `.github/scripts/issue_closure.mjs` | Quy tắc minh chứng khi đóng issue và khi PR đóng issue |
| `.github/scripts/issue_closure.test.mjs` | Test quy tắc minh chứng |
| `.github/scripts/issue_intake.mjs` | Quy tắc mục bắt buộc, nhãn trạng thái và điều kiện `ready` |
| `.github/scripts/issue_intake.test.mjs` | Test quy tắc nhận issue, đọc các mẫu thật |
| `.github/scripts/issue_sync.mjs` | Đọc issue hoặc PR từ GitHub rồi áp quy tắc; không có `--apply` thì chỉ in |
| `.github/scripts/release_bundle.mjs` | Dựng app phát hành không mang đường dẫn máy dựng, rồi kiểm đường dẫn, bản macOS tối thiểu và in SHA-256 |
| `.github/scripts/release_bundle.test.mjs` | Test đường dẫn còn sót và bản macOS khai sai |
| `.github/scripts/dependency_advisories.mjs` | Hỏi OSV về mọi gói trong hai tệp khoá; không hỏi được thì báo là chưa kiểm |
| `.github/scripts/dependency_advisories.test.mjs` | Test gói có lỗ hổng, danh sách chấp nhận quá hạn và dịch vụ hỏng |
| `.github/scripts/issue_text.mjs` | Tách mục và tiêu chí từ thân issue |
| `.github/workflows/issues.yml` | Áp quy tắc mỗi khi issue được tạo, sửa, đổi nhãn, đóng hoặc mở lại |
| `.github/workflows/dependencies.yml` | Kiểm cảnh báo bảo mật của thư viện mỗi tuần và khi PR đổi tệp khoá |
| `.github/accepted_advisories.json` | Cảnh báo đã chấp nhận, kèm lý do và ngày phải xem lại |

## Đặt tệp mới ở đâu

Đi từ trên xuống, dừng ở dòng đầu tiên khớp.

| Cần thêm | Đặt ở |
|---|---|
| Lệnh mới, tham số, câu chữ hiện ra | `src/commands.rs` |
| Trường, cảnh báo hoặc metadata trong JSON | `src/output.rs`, rồi sinh lại schema |
| Mã lỗi | `src/error.rs` |
| Khả năng của lõi | Module có sẵn cùng trách nhiệm; không có thì module mới trong `src/` |
| Test một hàm nội bộ | Trong chính module đó |
| Test hành vi | `tests/`, tệp cùng tên module |
| Lệnh trang được gọi | `desk/src/commands.rs`, `desk/build.rs`, `desk/capabilities/main.json` và `ui/src/core.ts` |
| Màn mới | `ui/src/screens/` |
| Thành phần dùng ở nhiều màn | `ui/src/kit/` |
| Yêu cầu | `docs/requirements/registry.yaml` |
| Quyết định khó đảo ngược | ADR mới |
| Thuật ngữ hoặc trường dữ liệu | `docs/product/dictionary.md` |

## Khi nào chia nhỏ

Giữ `src/` phẳng cho tới khi có một trong các dấu hiệu sau. Chia sớm làm khó tìm hơn mà chưa có lợi.

| Dấu hiệu | Việc làm |
|---|---|
| Một module vượt khoảng 500 dòng hoặc có hai lý do để sửa | Chuyển thành thư mục `src/<module>/` |
| Từ ba module trở lên cùng phục vụ một khả năng | Gom vào một thư mục theo khả năng đó |
| Có sản phẩm thứ hai dùng lõi | Tách crate, viết ADR trước |
| Một thư mục tài liệu vượt khoảng 10 tệp, trừ ADR | Chia theo người đọc |

Thiếu `repository_root` thì chỉ xem các phiên cùng cây. Desk từ chối trả diff nếu phiên không còn kết nối với nhật ký của đúng thư mục thực.
