# Từ điển

Một khái niệm dùng một tên ở mọi nơi. Cột "Trong mã" là tên bắt buộc khi đặt tên định danh.

Tên thư mục và tệp tra ở [từ điển thư mục](../architecture/structure.md).

## Thuật ngữ

| Tiếng Việt | Trong mã | Nghĩa |
|---|---|---|
| Tài nguyên phiên agent | `AgentResources` | Mẫu CPU, bộ nhớ, số tiến trình đọc được, số lần đọc thiếu và dấu hiệu tải cao kéo dài trong phiên PTY |
| Số đo hàng chờ khởi động | `SchedulerMetrics` | Ảnh chụp hàng chờ và kết quả cấp suất của một bộ quản lý agent |
| Nhóm cấp suất | `StartupResource` | CLI nội bộ, máy chủ model hoặc một nhà cung cấp đám mây |
| Số đo cấp suất | `StartupMetrics` | Số lượt chờ, đang giữ suất, đã cấp (gồm lượt mượn), hết hạn và phân vị thời gian chờ |
| Terminal | `Terminal` | Phiên PTY chạy shell do người dùng chọn, có đầu ra chỉ giữ trong bộ nhớ |
| Trạng thái terminal | `TerminalExitStatus` | Mã thoát hoặc tín hiệu kết thúc shell để giao diện hiển thị |
| Giám sát viên | `Supervisor` | Chủ sở hữu các phiên terminal và dừng chúng khi đóng |
| Tiến trình giữ phiên | `host_sessions` | Tiến trình riêng giữ PTY của terminal và agent, Desk điều khiển qua Unix socket |
| Hồ sơ phiên | `AgentRecord` | Thông tin đủ để dựng lại một phiên agent khi mở lại Desk, tiến trình giữ phiên giữ hộ trong RAM |
| Tiến trình canh | `Guard` | Tiến trình đi kèm tiến trình giữ phiên, dừng các phiên terminal còn sót khi tiến trình đó không còn |
| Hàng đợi khởi tạo agent | `LaunchQueue` | Giới hạn số lượt đang chuẩn bị mở agent và số yêu cầu chờ trong Desk |
| Sandbox của agent | `AgentSandbox` | Giới hạn Seatbelt Desk đặt quanh một phiên agent và mọi tiến trình con của nó |
| Cấu hình khởi chạy | `LaunchConfig` | Cấu hình Desk sinh cho một phiên opencode: quyền, địa chỉ model, model và server MCP |
| Thư mục trạng thái | `StateFolder` | Nơi một CLI giữ cấu hình và phiên của nó, do adapter khai báo để agent ghi được |
| Nơi chạy mạng | `Network` | `Cloud` ra được mạng, `Local` chỉ kết nối loopback |
| Thư mục tạm của phiên | `TemporaryFolder` | Thư mục tạm riêng của một phiên agent, bị xoá khi phiên kết thúc |
| Server MCP dùng chung | `SharedServer` | Server MCP người dùng thêm một lần trong Desk để truyền cho các agent |
| Kiểm server MCP | `McpCheck` | Một lần gửi `initialize`, chỉ khi người dùng thêm hoặc bấm kiểm lại |
| Chuyển về FLOW | `McpMove` | Thêm server của agent vào FLOW rồi gỡ mục đó khỏi cấu hình agent, có bản sao lưu |
| Nơi gửi | `Destination` | Máy nhận dữ liệu của server: trên máy này, host bên ngoài hoặc chưa rõ |
| Yêu cầu thoát | `Termination` | macOS muốn thoát Desk: `Requested` khi thoát từ Dock, `SessionEnding` khi đăng xuất, khởi động lại hoặc tắt máy |
| Phần được chọn | `Pick` | Một tệp, hoặc các dòng của một tệp, để stage, bỏ stage hoặc bỏ thay đổi |
| Bỏ thay đổi | `discard` | Đưa phần chưa stage về bản đã stage, có hoàn tác |
| Khung Terminal | `TerminalDock` | Vùng ở đáy workspace chứa các tab terminal |
| Ô | `TerminalPane` | Một terminal trong tab; một tab chia được thành nhiều ô |
| Không gian làm việc | `Workspace` | Các tệp đọc được của một repo, kèm số tệp bị bỏ qua và số dòng bị che |
| Tệp nguồn | `SourceFile` | Một tệp văn bản đã qua bộ lọc bí mật |
| Đi tới | `QuickOpen` | Bảng nhảy tới tab, worktree, repo hoặc tệp bằng `⌘P`; `⌘K` hoặc `>` để tìm chức năng |
| Menu ngữ cảnh | `ContextMenu` | Menu mở bằng chuột phải trên tab, nhóm tab, worktree hoặc phiên agent |
| Phạm vi đóng tab | `CloseScope` | Tab khác, tab bên phải hoặc tab cùng worktree trong nhóm hiện tại |
| Hoạt động | `ActivityList` | Danh sách phiên agent ở thanh bên, xếp theo trạng thái, kèm tệp đã đổi |
| Cần review | `ReviewItem` | Phiên đã xong hoặc dừng mà thay đổi của cây chưa ghi nhận kiểm tra đạt hoặc chưa duyệt diff, kèm lý do |
| Nội dung sẽ gửi | `RequestDocument` | Hai cách xem cùng một yêu cầu. Markdown trình bày nhiệm vụ và các đoạn trích riêng. Nguyên văn hiển thị đúng chuỗi được chép hoặc gửi |
| Yêu cầu cho agent | `AgentRequest` | Bản nháp nhiệm vụ và ngữ cảnh, người dùng xem trước rồi gửi vào một phiên Desk đang chạy |
| Ngữ cảnh được chọn | `ContextAttachment` | Các dòng người dùng chủ động chọn kèm vào yêu cầu, có nguồn và phạm vi dòng |
| Ngữ cảnh đã cũ | `StaleContext` | Đoạn đã chọn không còn khớp với tệp lúc bấm gửi, kèm bản hiện tại hoặc nguyên nhân không đọc lại được |
| Trạng thái nghiệm thu diff | `ReviewProgress` | Kết quả kiểm tra người dùng ghi nhận, bằng chứng và việc duyệt diff. Giữ cảnh báo thất bại tới khi ghi nhận đạt trên cùng phiên bản. Trạng thái tách khỏi trạng thái tiến trình, chỉ giữ trong bộ nhớ |
| Khoảng agent chạy | `AgentRun` | Lúc bắt đầu, lúc kết thúc và các đoạn có đầu ra của một phiên, dùng để gán tệp |
| Hộp tin | `Inbox` | Các lần agent chuyển sang chờ, xong hoặc lỗi và thông báo bản mới của Desk |
| Thông báo nổi | `Toast` | Thẻ báo mục mới của hộp tin, chỉ hiện trong cửa sổ Desk |
| Không gán agent | `unassigned` | Tệp đổi khi không có agent nào chạy, hoặc của phiên đã đóng |
| Danh sách tệp | `FileList` | Tên các tệp mở được của một worktree, không kèm nội dung |
| Lý do không hiện | `OmitReason` | Vì sao một mục không có tên trong danh sách tệp: `ignored`, `not_regular`, `nested_repository` hoặc một lý do bỏ qua |
| Thư mục đang mở | `OpenedFolder` | Thư mục Desk đang mở; trang không tự đổi được |
| Đoạn | `Chunk` | Một khai báo hoặc một phần của nó, tối đa 40 dòng liền nhau, là đơn vị được xếp hạng |
| Vùng | `Region` | Khoảng dòng của một khai báo hoặc phần mã giữa các khai báo, chưa chia theo giới hạn 40 dòng |
| Tên khai báo | `Region.names` | Tên hàm, kiểu, hằng mà vùng khai báo, được cộng điểm khi khớp truy vấn |
| Từ mở rộng | `vietnamese::expand` | Từ tiếng Anh thêm vào truy vấn khi khớp một mục trong từ điển Việt–Anh, tính điểm thấp hơn từ gốc |
| Trọng số tệp | `file_weight` | Hệ số nhân điểm từng đoạn theo đường dẫn bản dịch và bản dựng trùng nguồn |
| Viết lại truy vấn | `--rewrite` | CLI dùng model tại máy để bổ sung từ tìm kiếm tiếng Anh |
| Truy vấn tìm kiếm | `SearchQuery` | Từ gốc, từ do từ điển thêm và từ mới do model gợi ý, mỗi từ chỉ tính một lần |
| Tỉ lệ tìm đúng trong năm đoạn đầu | `hit@5` | Số câu có tệp bằng chứng trong năm đoạn đầu chia cho số câu có bằng chứng cần tìm |
| Tối đa 3 lần tìm | `MAX_SEARCHES` | Cách đo cổng M3: lần 1 là câu hỏi gốc, các lần sau model tại máy tự viết truy vấn. Câu trúng nếu tệp bằng chứng chính vào năm đoạn đầu của bất kỳ lần nào |
| Chuỗi lần tìm | `Trail` | Các lần tìm của một câu khi chấm, kèm thời gian và lỗi model nếu có |
| Kết quả | `Hit` | Một đoạn khớp câu tìm, có đường dẫn và dòng |
| Bỏ qua | `skipped` | Cả tệp hoặc thư mục không được đọc, luôn có lý do |
| Che | `redacted` | Một dòng bị thay bằng `[redacted]` vì giống bí mật |
| Bị loại | `omitted` | Một phần không vừa ngân sách, được nêu tên |
| Gói ngữ cảnh | `ContextPack` | Văn bản đưa cho model: việc cần làm, luật, mã |
| Tệp chỉ định | `context --path` | Đường dẫn tương đối trong tập đã quét. Sau luật bắt buộc, ưu tiên một đoạn mỗi tệp theo thứ tự yêu cầu trong giới hạn chung. Lấy đoạn khớp tốt nhất hoặc đoạn đầu có nội dung theo ADR-0023 khi không khớp. Đếm tệp không có dữ liệu và tệp quá giới hạn riêng. |
| Ngân sách | `budget` | Mặc định 8.000 token ước lượng cho `context`. Riêng `ask` dùng tối đa 32.000 token mỗi yêu cầu theo mặc định, gồm dự phòng sinh và giới hạn bởi ngữ cảnh máy chủ. Mỗi lần tìm BM25 trong `ask` mặc định lấy tám đoạn. Trong Desk, hai số này đổi được ở Cài đặt: 8.000 đến 32.000 token và 1 đến 20 đoạn |
| Token | `token` | Đơn vị model đọc; FLOW ước lượng theo byte, trừ `bench` đếm thật |
| Vị trí bằng chứng | `Evidence.source`, `Evidence.start_line`, `Evidence.end_line` | Nguồn đã hiển thị và khoảng dòng do model chọn, tính cả hai đầu |
| Phạm vi hàm | `Routine` | Tệp, tên hàm, chủ sở hữu nếu biết và khoảng dòng từ khai báo đến dấu đóng |
| Ý | `Statement` | Một điều trong câu trả lời, kèm trích dẫn |
| Trích dẫn | `Citation` | Đường dẫn, dòng và nguyên văn, do FLOW tìm ra |
| Chưa kiểm được | `unverified` | Ý không có trích dẫn hợp lệ hoặc không qua bước đối chiếu bằng chứng |
| Runtime | `Runtime` | Chương trình chạy model, như `llama-server` |
| Loopback | `LoopbackEndpoint` | Địa chỉ chỉ máy này gọi được |
| Lượt đầu | `run` | Yêu cầu chưa có cache |
| Lượt sau | `follow_up` | Yêu cầu nối tiếp câu trả lời trước, dùng lại cache |
| Luật critical | `is_critical` | Luật không bao giờ được cắt khỏi ngữ cảnh |
| Nhiệm vụ | `Task` | Một việc cụ thể người dùng giao cho worker agent |
| Lần giao | `Dispatch` | Một lần giao nhiệm vụ cho một worker agent |
| Bản bàn giao | `Handoff` | Bản ghi bền trên máy về nhiệm vụ, trạng thái và tham chiếu bằng chứng để tiếp tục việc. Xem [phiếu thử bàn giao theo README](handoff-trial.md) |
| Trở ngại | `Blocker` | Vấn đề có lý do cụ thể đang ngăn nhiệm vụ tiếp tục |

Dễ nhầm:

- **FLOW** là dự án này. **FLOW Harness** là dự án riêng về quy trình, lệnh của nó là `flow` (ADR-0001).
- **Bỏ qua** áp dụng cho tệp hoặc thư mục, **che** cho dòng, **bị loại** cho phần không vừa ngân sách.
- **Mốc** (M0 đến M5, gồm cả M2.5 giữa M2 và M3) là giai đoạn trong lộ trình. **Cổng** là số đo phải đạt để sang mốc sau.

## Trường dữ liệu

Mọi trường FLOW đang xuất ra JSON. `tests/docs.rs` báo lỗi khi bảng thiếu hoặc thừa trường so với mã. Lớp bọc chung cho các trường này nằm ở [chuẩn đầu ra](../architecture/output-contract.md).

### Tìm kiếm và ngữ cảnh

Mẫu kiểm tra `tests/support/worktree.rs` dùng cùng một hàm ở cây chính và worktree với nội dung khác nhau để đối chiếu trích dẫn, kết quả tìm kiếm và cảnh báo bỏ tệp.

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `Hit.path` | chuỗi | Đường dẫn tính từ gốc repo, dùng dấu `/` |
| `Hit.start_line` | số nguyên | Dòng đầu, đếm từ 1 |
| `Hit.end_line` | số nguyên | Dòng cuối, tính cả dòng này |
| `Hit.score` | số thực | Điểm khớp; chỉ so sánh trong cùng một câu tìm |
| `Hit.text` | chuỗi | Nội dung đoạn, đã che bí mật |
| `ExactHit.path` | chuỗi | Đường dẫn tính từ thư mục gốc, dùng dấu `/` |
| `ExactHit.repository` | chuỗi | Tên repo chứa tệp hoặc `.` cho tệp lẻ |
| `ExactHit.start_line` | số nguyên | Dòng khớp, đếm từ 1 |
| `ExactHit.end_line` | số nguyên | Dòng cuối, tính cả dòng này |
| `ExactHit.start_column` | số nguyên | Cột ký tự bắt đầu, đếm từ 1 |
| `ExactHit.end_column` | số nguyên | Cột ký tự kết thúc, không tính cột này |
| `ExactHit.text` | chuỗi | Dòng khớp đã che bí mật |
| `ExactHit.score` | số thực | Điểm tương thích với cấu trúc `Hit`; tìm chính xác luôn trả `0` |
| `RepositoryListing.repos` | danh sách `Repository` | Repo tìm được trong thư mục đã chọn |
| `RepositoryListing.skipped` | số nguyên | Số repo không đọc được và mục symlink không đi theo |
| `Repository.path` | chuỗi | Đường dẫn repo |
| `Repository.readable` | đúng hoặc sai | Repo có đọc được trạng thái git không |
| `Repository.reason` | chuỗi hoặc null | Lý do repo không đọc được |
| `Repository.branch` | chuỗi hoặc null | Nhánh của worktree gốc |
| `Repository.worktrees` | danh sách `Worktree` | Các worktree của repo |
| `Worktree.path` | chuỗi | Đường dẫn worktree |
| `Worktree.branch` | chuỗi hoặc null | Nhánh; null nếu tách rời |
| `Worktree.detached` | đúng hoặc sai | HEAD không gắn với nhánh |
| `Worktree.changed` | số nguyên | Số tệp đã theo dõi có thay đổi |
| `Worktree.untracked` | số nguyên | Số tệp chưa theo dõi, kể cả từng tệp trong thư mục mới; danh sách của Git dài quá 1 MiB thì mỗi thư mục mới tính là một |
| `Worktree.upstream` | chuỗi hoặc null | Nhánh remote đang theo, như `origin/main`; chưa đặt upstream thì là nhánh cùng tên đã có trên remote |
| `Worktree.is_upstream_gone` | đúng hoặc sai | Nhánh remote đang theo đã bị xoá, theo lần fetch gần nhất |
| `Worktree.ahead` | số nguyên | Số commit đi trước upstream |
| `Worktree.behind` | số nguyên | Số commit đi sau upstream |
| `WorktreeList.worktrees` | danh sách `WorktreeChoice` | Các worktree nằm trong phạm vi thư mục đã mở |
| `WorktreeList.unreadable` | danh sách `UnreadableRepository` | Repo không đọc được, kèm lý do |
| `WorktreeList.skipped` | số nguyên | Số repo và mục không hiện |
| `WorktreeChoice.id` | chuỗi hoặc null | Đường dẫn tương đối dùng để chọn worktree; null nếu ở ngoài thư mục đã mở |
| `WorktreeChoice.kind` | `git` hoặc `folder` | Repo git hoặc thư mục thường |
| `WorktreeChoice.path` | chuỗi | Đường dẫn worktree |
| `WorktreeChoice.repository` | chuỗi | Tên thư mục repo |
| `WorktreeChoice.base_branch` | chuỗi hoặc null | Nhánh gốc của repo |
| `WorktreeChoice.branch` | chuỗi hoặc null | Nhánh worktree; null nếu tách rời |
| `WorktreeChoice.changed` | số nguyên | Số tệp đã theo dõi có thay đổi |
| `WorktreeChoice.untracked` | số nguyên | Như `Worktree.untracked` |
| `UnreadableRepository.path` | chuỗi | Đường dẫn repo không đọc được |
| `UnreadableRepository.reason` | chuỗi | Lý do không đọc được repo |
| `BranchRef.name` | chuỗi | Tên nhánh local |
| `BranchRef.head` | chuỗi | SHA tại HEAD của nhánh local |
| `ChangedPath.path` | chuỗi | Đường dẫn tệp đã đổi, tính từ worktree; nằm trong hồ sơ phiên |
| `ChangedPath.status` | như `ChangedFile.status` | Loại thay đổi Git báo |
| `ChangedPath.is_folder` | đúng hoặc sai | Mục là thư mục |
| `ChangedPath.modified` | thời điểm hoặc null | Giờ sửa của tệp; null khi tệp không còn |
| `StartPoint.worktree` | chuỗi | Cây được chụp điểm xuất phát |
| `StartPoint.branch` | chuỗi hoặc null | Nhánh tại thời điểm chụp, null nếu tách rời |
| `StartPoint.detached` | đúng hoặc sai | HEAD có tách rời khi chụp hay không |
| `StartPoint.head` | chuỗi | SHA HEAD tại thời điểm chụp |
| `StartPoint.branches` | danh sách `BranchRef` | Nhánh local và SHA tại thời điểm chụp |
| `StartPoint.changed_files` | số nguyên | Số tệp đang thay đổi tại thời điểm chụp |
| `BranchStep.from_branch` | chuỗi hoặc null | Nhánh rời đi, null nếu HEAD tách rời |
| `BranchStep.to_branch` | chuỗi hoặc null | Nhánh chuyển tới, null nếu HEAD tách rời |
| `BranchStep.operation` | `checkout` hoặc `rebase` | Thao tác tạo bước lịch sử |
| `BranchStep.onto` | chuỗi hoặc null | Nhánh hoặc SHA đích của rebase; null với checkout |
| `BranchStep.commits_on_from` | số nguyên có dấu | Delta commit trên nhánh rời đi; reset lùi có thể làm số này âm |
| `BranchTrail.worktree` | chuỗi | Cây có lịch sử được đọc |
| `BranchTrail.start_head` | chuỗi | SHA HEAD tại điểm xuất phát |
| `BranchTrail.current_head` | chuỗi | SHA HEAD hiện tại |
| `BranchTrail.steps` | danh sách `BranchStep` | Các lần chuyển nhánh kể từ điểm xuất phát |
| `BranchTrail.current_branch_commits` | số nguyên có dấu | Delta commit trên nhánh hiện tại kể từ điểm xuất phát hoặc bước chuyển gần nhất |
| `BranchTrail.new_branches` | danh sách `BranchRef` | Nhánh được tạo kể từ điểm xuất phát |
| `BranchTrail.changed_branches` | danh sách `BranchRef` | Nhánh có SHA đổi kể từ điểm xuất phát |
| `BranchTrail.unrecognized_entries` | số nguyên | Số dòng reflog không đọc được hoặc thao tác chưa nhận dạng |
| `WorktreeState.branch` | chuỗi hoặc null | Nhánh hiện tại, null nếu tách rời |
| `WorktreeState.detached` | đúng hoặc sai | HEAD hiện tại có tách rời hay không |
| `WorktreeState.head` | chuỗi | SHA HEAD hiện tại |
| `WorktreeState.branches` | danh sách `BranchRef` | Nhánh local và SHA hiện tại |
| `WorktreeState.changed_files` | số nguyên | Số tệp hiện đang thay đổi |
| `BranchPoll.worktree` | chuỗi | Cây được poll |
| `BranchPoll.current` | `WorktreeState` | Trạng thái mới nhất của cây |
| `BranchPoll.changed` | đúng hoặc sai | Theo dõi tệp Git hoặc trạng thái cây đã đổi kể từ điểm xuất phát |
| `BranchPoll.branch_changed` | đúng hoặc sai | Nhánh hiện tại khác nhánh lúc chụp |
| `DiffMode` | chuỗi | `since_start`, `against_base` hoặc `uncommitted` |
| `LabeledDiff.mode` | `DiffMode` | Kiểu diff được yêu cầu |
| `LabeledDiff.start_point_is_ancestor` | đúng, sai hoặc null | SHA xuất phát còn là tổ tiên HEAD hay không; null ngoài `since_start` |
| `LabeledDiff.fallback_reason` | chuỗi hoặc null | Lý do dùng merge-base thay điểm xuất phát; null với nhánh tạo sau lúc bắt đầu, vì merge-base là mốc của nhánh đó |
| `LabeledDiff.report` | `DiffReport` | Nội dung diff đã qua bộ lọc và che bí mật |
| `Changes.branch` | chuỗi hoặc null | Nhánh đang đứng; null khi `HEAD` tách rời |
| `Changes.head` | chuỗi hoặc null | Commit hiện tại; null khi nhánh chưa có commit |
| `Changes.upstream` | chuỗi hoặc null | Nhánh remote đang theo |
| `Changes.ahead` | số nguyên | Số commit chưa có ở `upstream`, theo lần fetch gần nhất |
| `Changes.behind` | số nguyên | Số commit của `upstream` chưa có ở đây, theo lần fetch gần nhất |
| `Changes.is_pushed` | boolean | Commit đang đứng đã nằm ở một nhánh remote, theo lần fetch gần nhất; khi đó không amend được |
| `Changes.pending` | chuỗi hoặc null | Việc đang dở: `merge`, `rebase`, `cherry_pick` hoặc `revert` |
| `Changes.rebasing` | chuỗi hoặc null | Nhánh đang được rebase; khi đó `branch` là null |
| `Changes.conflicts` | danh sách chuỗi | Tệp còn xung đột |
| `Changes.is_settled` | boolean | Trạng thái Git, thế hệ index và dấu tệp trước và sau lượt dựng diff trùng nhau; false nếu lần đối chiếu cuối vẫn khác khi hết lượt hoặc hết ngân sách thử lại, khi đó Desk đang hiện sẽ đọc lại |
| `Conflicts.operation` | chuỗi hoặc null | Như `Changes.pending`; null khi xung đột do pop stash. Lệnh `read_conflicts` trả kèm `agents` theo tệp: mã phiên có dòng ở `current` và `incoming` |
| `Conflicts.current` | `ConflictEnd` | Bên đang nhận; khi rebase là nhánh đích |
| `Conflicts.incoming` | `ConflictEnd` | Bên được đưa vào; khi rebase là nhánh đang được rebase |
| `Conflicts.files` | danh sách `ConflictFile` | Tệp còn xung đột và tệp đã resolve trong lần merge hoặc rebase này |
| `ConflictEnd.branch` | chuỗi hoặc null | Nhánh ở bên đó; null khi không xác định được |
| `ConflictEnd.commit` | chuỗi hoặc null | Commit ở bên đó |
| `ConflictFile.path` | chuỗi | Đường dẫn tệp |
| `ConflictFile.state` | chuỗi | Mã hai chữ của Git: `UU`, `AA`, `DU`, `UD`, `AU`, `UA` hoặc `DD` |
| `ConflictFile.is_resolved` | boolean | Đã resolve |
| `Conflict.path` | chuỗi | Đường dẫn tệp |
| `Conflict.revision` | chuỗi | Mã SHA-256 của tệp và các bản trong index, gửi lại khi resolve |
| `Conflict.hunks` | danh sách `ConflictHunk` | Từng khối xung đột. Lệnh `read_conflict` trả kèm `agents` theo cùng thứ tự: mã phiên của hai bên |
| `Conflict.change` | `DiffReport` hoặc null | Phần bên còn tệp đã đổi, khi bên kia không có tệp |
| `Conflict.skipped` | chuỗi hoặc null | Lý do không hiện nội dung; chỉ chọn được một bên |
| `ConflictHunk.before` | danh sách chuỗi | Tối đa ba dòng trước khối |
| `ConflictHunk.current` | `HunkSide` | Phần của bên đang nhận |
| `ConflictHunk.incoming` | `HunkSide` | Phần của bên được đưa vào |
| `ConflictHunk.after` | danh sách chuỗi | Tối đa ba dòng sau khối |
| `ConflictHunk.redacted_lines` | số nguyên | Số dòng đã che; lớn hơn 0 thì không gõ tay được |
| `HunkSide.first_line` | số nguyên hoặc null | Dòng đầu trong bản của bên đó; null khi bên đó trống hoặc không tìm thấy |
| `HunkSide.lines` | danh sách chuỗi | Các dòng của bên đó |
| `Changes.staged_revision` | chuỗi hoặc null | Mã SHA-256 của `HEAD` và nội dung đã stage, gửi lại khi commit; null khi còn xung đột hoặc chưa xác minh được cùng nhánh, HEAD, index và trạng thái thao tác Git |
| `Changes.staged` | `DiffReport` | Phần đã stage so với `HEAD` |
| `Changes.unstaged` | `DiffReport` | Phần chưa stage, gồm tệp chưa theo dõi |
| `Changes.stamps` | bảng đường dẫn → chuỗi | Dấu của từng tệp chưa stage, lấy trước khi đọc diff; trang gửi lại ở `seen` khi stage, bỏ hoặc commit cả tệp |
| `Changes.secrets` | danh sách | Tệp giống secret chưa bị ignore; không gồm tệp mẫu như `.env.example` |
| `ExposedSecret.path` | chuỗi | Đường dẫn trong repo |
| `ExposedSecret.is_tracked` | đúng/sai | Đã `git add` hoặc commit trên nhánh này, tính từ điểm tách khỏi nhánh mặc định |
| `Branches.local` | danh sách `LocalBranch` | Nhánh cục bộ, commit mới nhất trước |
| `Branches.remote` | danh sách `RemoteBranch` | Nhánh remote theo lần fetch gần nhất |
| `RemoteBranch.name` | chuỗi | Tên kèm remote, như `origin/main` |
| `RemoteBranch.commit` | chuỗi | Mã commit nhánh đang trỏ tới, gửi lại khi merge hoặc rebase |
| `Branches.stashes` | danh sách `Stash` | Các stash của repo, dùng chung cho mọi worktree |
| `Branches.push_target` | `PushTarget` hoặc null | Remote nhận khi push; null khi repo chưa có remote hoặc không rõ dùng remote nào |
| `Branches.outgoing` | `Outgoing` hoặc null | Commit sắp push của nhánh đang mở; null khi không có remote, không ở nhánh nào hoặc chưa có commit |
| `OutgoingCommit.id` | chuỗi | Mã commit đầy đủ |
| `OutgoingCommit.subject` | chuỗi | Dòng đầu của lời nhắn |
| `Outgoing.branch` | chuỗi | Nhánh lúc đọc; trang gửi lại khi push hoặc sync |
| `Outgoing.commit` | chuỗi | Mã commit đỉnh lúc đọc; trang gửi lại khi push hoặc sync |
| `Outgoing.commits` | danh sách `OutgoingCommit` | Commit remote chưa có theo lần fetch gần nhất, mới nhất trước, tối đa 100 |
| `Outgoing.omitted` | số nguyên | Số commit không liệt kê |
| `LocalBranch.name` | chuỗi | Tên nhánh |
| `LocalBranch.commit` | chuỗi | Mã commit nhánh đang trỏ tới, gửi lại khi merge, rebase hoặc xoá nhánh |
| `LocalBranch.upstream` | chuỗi hoặc null | Nhánh remote đang theo |
| `LocalBranch.worktree` | chuỗi hoặc null | Cây khác đang mở nhánh này |
| `LocalBranch.committed_at` | số nguyên | Giây Unix của commit mới nhất |
| `Stash.commit` | chuỗi | Mã commit của stash |
| `Stash.message` | chuỗi | Tên stash do Git ghi |
| `Stash.created_at` | số nguyên | Giây Unix lúc tạo |
| `PushTarget.remote` | chuỗi | Tên remote |
| `PushTarget.addresses` | danh sách chuỗi | Mọi địa chỉ nhận khi push, đã bỏ tên và mật khẩu trong URL; trang gửi lại khi push hoặc sync |
| `PushTarget.fetch_address` | chuỗi | Địa chỉ Git lấy về khi fetch, đã bỏ tên và mật khẩu trong URL |
| `Commit.id` | chuỗi | Mã commit đầy đủ |
| `Commit.parents` | danh sách chuỗi | Mã các commit cha, cha thứ nhất đứng đầu |
| `Commit.author` | chuỗi | Tên tác giả |
| `Commit.authored_at` | số nguyên | Giây Unix lúc viết commit |
| `Commit.refs` | danh sách chuỗi | Nhánh, nhánh remote và tag trỏ vào commit |
| `Commit.subject` | chuỗi | Dòng đầu của lời nhắn |
| `History.commits` | danh sách `Commit` | Commit con luôn đứng trước commit cha |
| `History.has_more` | đúng hoặc sai | Còn commit cũ hơn chưa đọc |
| `CommitDetail.commit` | `Commit` | Commit đang xem |
| `CommitDetail.message` | chuỗi | Lời nhắn đầy đủ |
| `CommitDetail.diff` | `DiffReport` | Khác biệt so với cha thứ nhất, hoặc so với cây trống khi không có cha |
| `PullRequests.place` | chuỗi | Máy chủ, chủ sở hữu và tên repo nhận PR |
| `PullRequests.branch` | chuỗi | Nhánh đang đứng |
| `PullRequests.default_base` | chuỗi hoặc null | Nhánh mặc định trên GitHub |
| `PullRequests.methods` | danh sách chuỗi | Các cách merge repo cho phép: `squash`, `merge`, `rebase` |
| `PullRequests.subjects` | danh sách chuỗi | Tiêu đề tối đa 50 commit chưa có ở nhánh mặc định trên remote, cũ trước |
| `PullRequests.latest` | `PullRequest` hoặc null | PR đang mở của nhánh, không có thì PR mới nhất; bỏ qua PR từ fork |
| `PullRequest.number` | số nguyên | Số PR |
| `PullRequest.title` | chuỗi | Tiêu đề |
| `PullRequest.description` | `PullNote` | Mô tả, người mở và lúc mở PR |
| `PullRequest.state` | chuỗi | `open`, `merged` hoặc `closed` |
| `PullRequest.is_draft` | đúng hoặc sai | PR còn là bản nháp |
| `PullRequest.base` | chuỗi | Nhánh nhận |
| `PullRequest.head` | chuỗi | Mã commit mới nhất của PR, gửi lại khi merge |
| `PullRequest.merge_state` | chuỗi | Trạng thái merge GitHub trả về, viết thường: `clean`, `unstable`, `blocked`, `behind`, `dirty`, `draft`, `has_hooks` hoặc `unknown` |
| `PullRequest.review` | chuỗi hoặc null | `approved`, `changes_requested` hoặc `review_required` |
| `PullRequest.added` | số nguyên | Số dòng thêm |
| `PullRequest.removed` | số nguyên | Số dòng xoá |
| `PullRequest.changed_files` | số nguyên | Số tệp đổi |
| `PullRequest.checks` | danh sách `Check` | Check của commit mới nhất |
| `PullRequest.talk` | danh sách `PullEntry` | Bình luận và review, cũ trước |
| `PullRequest.omitted` | số nguyên | Số check, nhận xét và review chưa lấy vì vượt giới hạn mỗi lần đọc |
| `Check.name` | chuỗi | Tên check |
| `Check.workflow` | chuỗi hoặc null | Tên workflow |
| `Check.state` | chuỗi | `passed`, `failed`, `running`, `queued`, `cancelled` hoặc `skipped` |
| `Check.started_at` | chuỗi hoặc null | Lúc bắt đầu, ISO 8601 |
| `Check.completed_at` | chuỗi hoặc null | Lúc xong, ISO 8601 |
| `Check.page` | chuỗi hoặc null | Trang chi tiết GitHub trả về; Desk chỉ mở khi là trang job của đúng repo |
| `Check.steps` | danh sách `CheckStep` | Tối đa 50 bước của job, theo thứ tự chạy; trống khi check không phải GitHub Actions |
| `Check.steps_omitted` | số nguyên | Số bước chưa lấy |
| `CheckStep.name` | chuỗi | Tên bước |
| `CheckStep.state` | chuỗi | Như `Check.state` |
| `CheckStep.started_at` | chuỗi hoặc null | Lúc bắt đầu, ISO 8601 |
| `CheckStep.completed_at` | chuỗi hoặc null | Lúc xong, ISO 8601 |
| `CheckLog.lines` | danh sách `LogLine` | Tối đa 2.000 dòng, kết thúc không quá 200 dòng sau lỗi cuối cùng |
| `CheckLog.omitted_before` | số nguyên | Số dòng phía trước không trả về |
| `CheckLog.omitted_after` | số nguyên | Số dòng phía sau không trả về |
| `LogLine.kind` | chuỗi | `text`, `group` (tên bước), `warning`, `error` hoặc `redacted` |
| `LogLine.text` | chuỗi | Chữ của dòng, tối đa 4.000 ký tự; trống khi bị che |
| `LogLine.omitted` | số nguyên | Số ký tự bị cắt ở cuối dòng |
| `CommitCheck.commit` | chuỗi | Mã commit đầy đủ, đã push |
| `CommitCheck.state` | chuỗi | Kết quả CI gộp của commit: `passed`, `failed` hoặc `running`; commit không có CI thì không có trong danh sách |
| `PullNote.author` | chuỗi hoặc null | Tài khoản GitHub; null khi tài khoản đã xoá |
| `PullNote.is_bot` | đúng hoặc sai | GitHub ghi tài khoản là bot |
| `PullNote.written_at` | chuỗi hoặc null | Lúc viết, ISO 8601 |
| `PullNote.text` | chuỗi | Nội dung Markdown gốc |
| `PullEntry.note` | `PullNote` | Người viết, lúc viết và lời của bình luận hoặc review |
| `PullEntry.verdict` | chuỗi hoặc null | null là bình luận chung; review là `commented`, `approved`, `changes_requested`, `dismissed` hoặc `pending` |
| `PullEntry.threads` | danh sách `CodeThread` | Nhận xét trên mã gửi cùng review |
| `CodeThread.path` | chuỗi | Tệp được nhận xét |
| `CodeThread.line` | số nguyên hoặc null | Dòng được nhận xét; dòng không còn trong diff thì là số dòng lúc viết |
| `CodeThread.is_resolved` | đúng hoặc sai | Đã đánh dấu giải quyết |
| `CodeThread.is_outdated` | đúng hoặc sai | Mã ở chỗ nhận xét đã đổi |
| `CodeThread.code` | danh sách `DiffLine` | Tối đa 5 dòng diff ngay trên nhận xét, dòng giống bí mật đã che |
| `CodeThread.code_omitted` | số nguyên | Số dòng của khối diff nằm phía trên không gửi |
| `CodeThread.code_hidden` | chuỗi hoặc null | Lý do ẩn đoạn mã, như `omitted[].reason` của diff |
| `CodeThread.notes` | danh sách `PullNote` | Nhận xét gốc rồi các trả lời |
| `Blame.commits` | danh sách `BlamedCommit` | Các commit đã viết những dòng của tệp |
| `Blame.lines` | danh sách số nguyên hoặc null | Vị trí trong `commits` của từng dòng; null là dòng chưa commit |
| `ShownImage.media_type` | chuỗi | Kiểu ảnh nhận theo byte đầu tệp: PNG, JPEG, GIF, WebP, ICO hoặc AVIF |
| `ShownImage.bytes` | số nguyên | Cỡ tệp ảnh, tối đa 8 MB |
| `ShownImage.base64` | chuỗi | Nội dung ảnh gửi sang trang |
| `CommitDraft.message` | chuỗi | Nội dung commit model soạn: tiêu đề, và thân khi commit trước của nhánh có thân |
| `CommitDraft.unread` | danh sách chuỗi | Tệp đã stage mà model chưa đọc hết: bị ẩn, bị cắt hoặc vượt giới hạn diff |
| `BlamedCommit.id` | chuỗi | Mã commit đầy đủ |
| `BlamedCommit.author` | chuỗi | Tên tác giả |
| `BlamedCommit.authored_at` | số nguyên | Giây Unix lúc viết commit |
| `BlamedCommit.subject` | chuỗi | Dòng đầu của lời nhắn |
| `FileText.lines` | danh sách chuỗi | Các dòng của bản tệp, dòng giống bí mật thay bằng `[redacted]` |
| `FileText.redacted_lines` | số nguyên | Số dòng đã che |
| `RunningAgent.id` | số nguyên | Mã phiên đang chạy trong cây |
| `RunningAgent.name` | chuỗi | Tên agent của phiên |
| `DiffReport.worktree` | chuỗi | Worktree được đọc |
| `DiffReport.base_branch` | chuỗi | Gốc diff: `--base`, rồi `origin/HEAD`, `main`, `master`; diff theo điểm xuất phát dùng `start_point` hoặc `merge-base`, diff chưa commit dùng `HEAD` |
| `DiffReport.merge_base` | chuỗi | Mã commit của merge-base giữa gốc và HEAD |
| `DiffReport.files` | danh sách `DiffFile` | Tệp có diff đã lọc, gồm tệp văn bản mới chưa theo dõi. Submodule đổi commit là một tệp có hai dòng `Subproject commit`; thay đổi chưa commit bên trong submodule không tính |
| `DiffReport.omitted` | danh sách `OmittedFile` | Tệp đã đổi nhưng không hiện nội dung, kèm lý do |
| `DiffReport.redacted_lines` | số nguyên | Số dòng diff bị che |
| `DiffReport.truncated` | đúng hoặc sai | Diff đã chạm giới hạn kích thước |
| `DiffFile.path` | chuỗi | Đường dẫn tệp trong repo |
| `DiffFile.status` | chuỗi | `added`, `modified`, `deleted`, `renamed` hoặc `untracked` |
| `DiffFile.old_path` | chuỗi hoặc null | Tên cũ khi tệp đổi tên. Một trong hai tên thuộc loại phải bỏ qua thì mọi lần đổi tên trong diff hiện thành một tệp xoá và một tệp mới |
| `DiffFile.hunks` | danh sách `DiffHunk` | Các đoạn diff |
| `DiffHunk.header` | chuỗi | Khoảng dòng hai phía của hunk, không kèm dòng ngữ cảnh của git |
| `DiffHunk.lines` | danh sách `DiffLine` | Các dòng đã che bí mật |
| `DiffLine.kind` | chuỗi | Dấu dòng: khoảng trắng, thêm hoặc xoá |
| `DiffLine.old_line` | số nguyên hoặc null | Số dòng ở bản gốc |
| `DiffLine.new_line` | số nguyên hoặc null | Số dòng ở bản mới |
| `DiffLine.text` | chuỗi | Nội dung đã lọc |
| `OmittedFile.path` | chuỗi | Tệp bị bỏ qua |
| `OmittedFile.reason` | chuỗi | `sensitive_path`, `hidden`, `build_directory`, `lock_or_minified`, `binary`, `not_text`, `not_a_file`, `too_large`, `size_limit`, `unreadable`, hoặc `whitespace_only` khi xem commit và bỏ qua khoảng trắng |
| `OmittedFile.status` | chuỗi hoặc null | Trạng thái Git như `DiffFile.status`; null khi không xác định được |
| `OmittedFile.added` | số nguyên hoặc null | Số dòng thêm; null với tệp nhị phân, tệp chưa theo dõi hoặc diff bị cắt |
| `OmittedFile.removed` | số nguyên hoặc null | Số dòng xoá, như `added` |
| `ContextPack.budget_tokens` | số nguyên | Ngân sách được yêu cầu |
| `ContextPack.used_tokens` | số nguyên | Số token ước lượng đã dùng |
| `ContextPack.included` | danh sách chuỗi | Tên các phần đã đưa vào |
| `ContextPack.omitted` | danh sách chuỗi | Tên các phần không vừa ngân sách |
| `ContextPack.text` | chuỗi | Văn bản hoàn chỉnh cho model |
| `ContextSource.worktree` | chuỗi hoặc null | Tên thư mục của cây, không kèm đường dẫn; null khi tên giống bí mật |
| `ContextSource.branch` | chuỗi hoặc null | Nhánh đang mở; null khi tách khỏi nhánh, tên giống bí mật hoặc không đọc được Git |
| `ContextSource.commit` | chuỗi hoặc null | Mã commit đầy đủ lúc trả lời; null khi chưa có commit hoặc không đọc được Git |
| `ContextSource.problem` | chuỗi hoặc null | Lý do không đọc được trạng thái Git, hoặc có tệp đổi trong lúc đọc |
| `ContextSource.excerpts` | danh sách | Nguồn của từng đoạn trong `data`, cùng thứ tự |
| `SourceExcerpt.label` | chuỗi | Tên đoạn, trùng tên trong `ContextPack.included`; với tìm mã là `code <đường dẫn>:<dòng>` |
| `SourceExcerpt.basis` | chuỗi | `file` đọc từ tệp, `project_rule` luật do dự án viết, `agent_report` plan hoặc ghi nhớ do agent khai |
| `SourceExcerpt.has_uncommitted_changes` | đúng/sai hoặc null | Tệp khác commit nêu trên hay không; null khi không phải mã, không đọc được Git, Git không theo dõi thay đổi của tệp (chưa có trong index mà bị bỏ qua, hoặc có cờ `assume-unchanged`, `skip-worktree`) hoặc mục index đổi giữa hai lần kiểm quanh Git status, hoặc đoạn không còn khớp với tệp sau khi đọc Git |
| `SourceExcerpt.digest` | chuỗi hoặc null | 16 ký tự đầu của SHA-256 trên nội dung đoạn đã che bí mật; đổi khi đoạn đổi |

### Desk

Trả về trang qua IPC, không có ở `--json` của CLI.

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `OpenedFolder.name` | chuỗi | Tên thư mục người dùng đã chọn |
| `OpenedFolder.path` | chuỗi | Đường dẫn đầy đủ của thư mục đó |
| `UnrestoredFile.path` | chuỗi | Tệp chưa hoàn tác được |
| `UnrestoredFile.reason` | chuỗi | Lý do, như tệp đã bị ghi lại sau khi bỏ |
| `RunningShell.path` | chuỗi | Cây chứa shell đang chạy, tương đối so với thư mục đang mở hoặc đường dẫn đầy đủ khi ở ngoài |
| `RunningShell.pane` | chuỗi | Mã ô, gửi lại qua `open_terminal` để nối vào shell đó |
| `ShellTab.root` | chuỗi | Thư mục đang mở lúc mở shell; rỗng với shell do bản cũ mở. Chỉ nằm trong hồ sơ ở tiến trình giữ phiên |
| `ShellTab.path` | chuỗi | Như `RunningShell.path` |
| `ShellTab.pane` | chuỗi | Như `RunningShell.pane` |
| `OpenedFile.path` | chuỗi | Đường dẫn tính từ gốc repo, dùng dấu `/` |
| `OpenedFile.lines` | danh sách chuỗi | Mọi dòng của tệp, đã che bí mật |
| `OpenedFile.redacted_lines` | số nguyên | Số dòng bị che trong tệp |
| `AgentSettings.worktree_directory` | đường dẫn hoặc null | Thư mục lưu trong cài đặt để tạo worktree agent |
| `AgentSettings.agents` | danh sách `AgentDefinition` | Các agent do người dùng cấu hình |
| `AgentSettings.agent_permission` | `ask`, `auto` hoặc `full_access` | Quyền chung của mọi agent; `ask` thì không ghi vào tệp |
| `AgentSettings.other` | bảng JSON | Các mục cài đặt khác được giữ nguyên khi lưu |
| `WorktreeSetup.setup` | chuỗi hoặc null | Lệnh chạy trong PTY riêng, thư mục là worktree mới |
| `WorktreeSetup.archive` | chuỗi hoặc null | Lệnh lưu trữ chạy trước khi xoá worktree |
| `WorktreeSetup.copy` | danh sách đường dẫn tương đối | Tệp chép từ worktree gốc; tệp có sẵn không bị ghi đè và tệp thiếu được báo |
| `WorktreeSetup.shared` | danh sách đường dẫn tương đối | Thư mục trong worktree gốc được liên kết vào worktree mới |
| `WorktreeSetup.startup` | `wait` hoặc `now` | Cách agent khởi chạy so với lệnh setup |
| `ResolvedWorktreeSetup.setup` | chuỗi hoặc null | Lệnh setup đang có hiệu lực |
| `ResolvedWorktreeSetup.archive` | chuỗi hoặc null | Lệnh archive đang có hiệu lực |
| `ResolvedWorktreeSetup.copy` | danh sách đường dẫn tương đối | Tệp sẽ chép khi tạo worktree |
| `ResolvedWorktreeSetup.shared` | danh sách đường dẫn tương đối | Thư mục sẽ liên kết khi tạo worktree |
| `ResolvedWorktreeSetup.startup` | `wait` hoặc `now` | Cách khởi chạy agent so với setup |
| `ResolvedWorktreeSetup.source` | `repo` hoặc `personal` | Nguồn cấu hình đang có hiệu lực; cài đặt cá nhân ưu tiên hơn repo |
| `ResolvedWorktreeSetup.approved` | đúng hoặc sai | Lệnh được phép chạy: cài đặt cá nhân luôn đúng, lệnh repo chỉ đúng khi đã duyệt |
| `AgentDefinition.name` | chuỗi | Tên chọn agent |
| `AgentDefinition.program` | đường dẫn hoặc tên | Chương trình người dùng chỉ định; chỉ có tên thì tìm trong `PATH` |
| `AgentDefinition.arguments` | danh sách chuỗi | Tham số cố định trong tệp cài đặt |
| `AgentDefinition.provider` | chuỗi | Nhà cung cấp nhận mã hoặc `local` |
| `AgentDefinition.enabled` | đúng hoặc sai | Agent đã được bật |
| `AgentDefinition.model` | chuỗi, có thể không có | Model truyền cho Claude hoặc Codex; không có thì theo mặc định của agent |
| `AgentDefinition.effort` | chuỗi, có thể không có | Mức suy luận truyền cho Claude hoặc Codex |
| `AgentDefinition.permission` | như `agent_permission`, có thể không có | Quyền riêng của agent; không có thì như mọi agent |
| `AgentDefinition.environment` | bảng tên và giá trị | Biến môi trường thêm khi chạy agent |
| `AgentDefinition.other` | bảng JSON | Mục khác của agent, giữ nguyên khi lưu |
| `AgentInfo.name` | chuỗi | Tên agent |
| `AgentInfo.provider` | chuỗi | Nhà cung cấp agent |
| `AgentInfo.family` | `claude`, `codex`, `opencode`, `agy` hoặc null | Họ agent theo tên tệp chương trình. Desk dùng họ để chọn cờ, cách làm mới model, tiếp tục phiên, truyền MCP và hiện logo. Giá trị null khi FLOW không nhận ra |
| `AgentInfo.enabled` | đúng hoặc sai | Trạng thái bật trong cài đặt |
| `AgentInfo.program_found` | đúng hoặc sai | Chương trình có ở đường dẫn cài đặt, hoặc có trong `PATH` khi chỉ ghi tên |
| `AgentInfo.program` | chuỗi | Chương trình trong cài đặt |
| `AgentInfo.default_program` | chuỗi hoặc null | Chương trình khi đặt lại; null với agent người dùng tự thêm |
| `AgentInfo.command_line` | chuỗi | Dòng lệnh sẽ chạy, đã đặt dấu nháy |
| `AgentInfo.model` | chuỗi hoặc null | Model đang lưu |
| `AgentInfo.effort` | chuỗi hoặc null | Mức suy luận đang lưu |
| `AgentInfo.permission` | như `agent_permission`, hoặc null | Quyền riêng đang lưu; null thì như mọi agent |
| `AgentInfo.arguments` | danh sách chuỗi | Tham số người dùng thêm |
| `AgentInfo.environment` | danh sách chuỗi | Tên biến môi trường, không có giá trị |
| `AgentInfo.capabilities` | ProviderCapabilities | Năng lực của cấu hình đang xét, chỉ đọc |
| `ProviderCapabilities.model` | chuỗi hoặc null | Mã model từ lựa chọn sau khi tính tham số nhập tay, null nếu chưa biết |
| `ProviderCapabilities.verified` | boolean | Tìm thấy mã đã chọn trong danh mục còn hiệu lực. Không xác nhận quyền tài khoản |
| `ProviderCapabilities.efforts` | danh sách chuỗi | Mức suy luận của model, dùng mức của adapter nếu model không công bố. Danh sách công bố rỗng vẫn là rỗng |
| `ProviderCapabilities.speeds` | danh sách chuỗi | Các lựa chọn tốc độ được phép, luôn gồm `inherit`. Chỉ có `fast` khi đã xác minh và không xung đột |
| `ProviderCapabilities.permissions` | danh sách chuỗi | Mức quyền Desk có thể truyền, rỗng khi CLI không có bộ cờ hoặc quyền do tham số tay quyết định |
| `ProviderCapabilities.discovery` | chuỗi | `program` hỏi CLI, `model_server` hỏi máy chủ tại máy, `none` không có đường dò |
| `ProviderCapabilities.discovery_recovery` | chuỗi | `manual` dò lại theo yêu cầu, `manual_backoff` có giới hạn theo địa chỉ, `none` không hỗ trợ dò. Không biểu thị thời gian còn lại |
| `ProviderCapabilities.resume` | boolean | Adapter có lệnh tiếp tục phiên, chưa kiểm tra phiên cụ thể |
| `AgentInfo.choices` | `AgentChoices` hoặc null | Danh sách chọn được. Giá trị null khi CLI không có bộ cờ cho model, mức suy luận và quyền, kể cả khi có hỗ trợ MCP |
| `AgentInfo.account` | AccountStatus hoặc null | Kết quả của lần làm mới còn hiệu lực và đúng hồ sơ, null khi không có bằng chứng |
| `AccountStatus.state` | chuỗi | signed_in, signed_out, unavailable, timeout hoặc invalid_response |
| `AccountStatus.plan` | chuỗi hoặc null | Tên gói đã chuẩn hóa nếu CLI xác nhận đăng nhập và trả gói nhận diện được |
| `AgentInfo.model_listing` | listed, not_listed hoặc null | Model đang chọn có tên trong danh mục hợp lệ hay không, null nếu chưa đối chiếu được |
| `AgentInfo.model_catalog_source` | chuỗi | Nguồn danh sách model đang hiện, như FLOW built-in, CLI hoặc máy chủ model |
| `AgentInfo.model_catalog_refreshed_at_ms` | số nguyên hoặc null | Thời điểm Unix mili giây lấy danh sách từ CLI hoặc máy chủ model; null nếu đang dùng danh sách tích hợp |
| `AgentInfo.model_catalog_error` | chuỗi hoặc null | Lý do lần làm mới gần nhất thất bại. Chỉ giữ danh sách, nguồn, thời điểm và lỗi của cùng tên agent và đường dẫn chương trình đã lưu |
| `AgentChoices.models` | danh sách chuỗi | Model chọn được |
| `AgentChoices.model_options` | danh sách ModelOption | Năng lực do CLI hoặc server công bố. Danh sách rỗng khi chỉ có gợi ý tích hợp |
| `ModelOption.id` | chuỗi | Mã model CLI chấp nhận |
| `ModelOption.display_name` | chuỗi hoặc null | Tên hiển thị |
| `ModelOption.resolved_id` | chuỗi hoặc null | Model mà alias trỏ tới khi dò |
| `ModelOption.efforts` | danh sách chuỗi hoặc null | Mức suy luận hỗ trợ, rỗng khi không hỗ trợ, null khi chưa rõ |
| `ModelOption.service_tiers` | danh sách chuỗi hoặc null | Hạng dịch vụ theo model, null khi chưa rõ |
| `ModelOption.default_effort` | chuỗi hoặc null | Mức suy luận mặc định |
| `ModelOption.default_service_tier` | chuỗi hoặc null | Hạng dịch vụ mặc định |
| `ModelOption.fast_mode` | boolean hoặc null | Hỗ trợ Fast theo Claude, null khi chưa rõ |
| `ModelOption.auto_mode` | boolean hoặc null | Hỗ trợ tự duyệt theo Claude, null khi chưa rõ |
| `AgentChoices.efforts` | danh sách chuỗi | Mức suy luận chọn được |
| `AgentInfo.added` | danh sách `AddedArguments` | Cờ hoặc cấu hình FLOW thêm khi chạy |
| `AddedArguments.choice` | `permission`, `model` hoặc `effort` | Mục sinh ra cờ |
| `AddedArguments.text` | chuỗi | Cờ và giá trị đã đặt dấu nháy, hoặc phần cấu hình tương ứng |
| `AgentInfo.set_by_arguments` | danh sách `permission`, `model`, `effort` | Mục đã đặt trong tham số nên FLOW không thêm cờ |
| `AgentInfo.is_unrestricted` | đúng hoặc sai | Lệnh cho agent toàn quyền |
| `ClosedPaths.closed` | danh sách | Nơi agent không đọc được, tính từ thư mục nhà |
| `ClosedPaths.opened` | danh sách chuỗi | Nơi mặc định đóng mà người dùng đã cho agent đọc lại |
| `ClosedPath.path` | chuỗi | Đường dẫn tính từ thư mục nhà, không có `~/` |
| `ClosedPath.is_default` | đúng/sai | Đúng khi Desk đóng sẵn, sai khi người dùng thêm |
| `AgentInfo.desk_sandbox` | chuỗi hoặc null | Tham số Desk thêm khi giữ sandbox thay CLI |
| `AgentInfo.dropped_arguments` | danh sách chuỗi | Tham số sandbox hoặc server người dùng gõ mà Desk bỏ qua |
| `AgentInfo.replaced_environment` | danh sách chuỗi | Tên biến môi trường người dùng đã đặt mà Desk thay, không có giá trị |
| `AgentInfo.ignored_project_files` | danh sách chuỗi | Tệp cấu hình agent của repo mà Desk không cho đọc |
| `AgentList.agents` | danh sách `AgentInfo` | Agent đã cấu hình và ba agent mặc định, kể cả khi không tìm thấy chương trình |
| `AgentList.permission` | như `agent_permission` | Quyền chung của mọi agent |
| `AgentList.path_error` | `ErrorBody` hoặc null | Lý do không lấy được `PATH` của shell đăng nhập; khác null thì đang dùng `PATH` hiện có |
| `AgentInfo.speed` | chuỗi | Tốc độ đang lưu, mặc định inherit |
| `Selection.model` | chuỗi hoặc null | Model của phiên; `model_origin` nói giá trị này từ đâu ra |
| `Selection.effort` | chuỗi hoặc null | Mức suy luận của phiên; `effort_origin` nói giá trị này từ đâu ra. Null khi agent để tự động hoặc chưa báo |
| `Selection.speed` | chuỗi | Lựa chọn tốc độ của Desk khi dựng lệnh |
| `Selection.permission` | chuỗi hoặc null | Mức quyền do Desk đặt, null khi dùng cờ riêng hoặc thiếu adapter |
| `Selection.model_origin` | `requested`, `last_read`, `in_use` | `requested`: Desk yêu cầu lúc mở, chưa đọc được từ agent. `in_use`: đọc được từ bản ghi của cuộc trò chuyện hiện tại. `last_read`: đọc được trước đó nhưng hiện không xác nhận được, vì agent sang cuộc trò chuyện chưa có dòng model, không rõ agent đang ở cuộc trò chuyện nào, hoặc bản ghi tạm không đọc được |
| `Selection.effort_origin` | như `model_origin` | Nguồn của effort, tính riêng với model. Đọc được một giá trị không xác nhận giá trị kia: đổi effort trước lượt đầu thì model vẫn là `requested`; đổi model mà agent không báo effort thì effort vẫn là `requested` |
| `AgentDefinition.speed` | `inherit`, `standard`, `fast` | Theo mặc định CLI, yêu cầu tốc độ thường hoặc yêu cầu Fast có thể tốn thêm phí. Khi lưu thiếu speed, giữ lựa chọn cũ trừ Fast khi đổi đích hoặc tham số |
| `AgentInfo.selection_error` | chuỗi hoặc null | Lý do lựa chọn lưu không dùng được với danh mục hiện tại |
| `AgentSessionInfo.selection` | đối tượng | Lựa chọn lúc dựng lệnh gồm model, effort, nguồn của từng giá trị, speed và permission. Quyền null khi cờ riêng quyết định. Model và effort đổi theo agent khi người dùng đổi trong terminal; trước đó, kể cả lúc chờ setup, cả hai nguồn là requested |
| `AgentSessionInfo.selection_error` | chuỗi hoặc null | Lý do không đọc được model mới nhất từ bản ghi của agent; `selection` giữ giá trị gần nhất |
| `AgentSessionInfo.id` | số nguyên | Mã phiên do bộ giám sát agent của Desk cấp, độc lập với mã phiên gốc của CLI |
| `AgentSessionInfo.name` | chuỗi | Tên phiên |
| `AgentSessionInfo.provider` | chuỗi | Nhà cung cấp hiện trên giao diện |
| `AgentSessionInfo.family` | `claude`, `codex`, `opencode`, `agy` hoặc null | Họ agent theo tên tệp chương trình, dùng để chọn logo; null khi FLOW không nhận ra |
| `AgentSessionInfo.branch` | chuỗi | Nhánh của cây lúc phiên bắt đầu |
| `AgentSessionInfo.worktree` | đường dẫn | Cây agent đang chạy |
| `AgentSessionInfo.owns_worktree` | đúng hoặc sai | Đúng khi FLOW tạo worktree cho phiên này; chỉ khi đó mới xoá được từ phiên |
| `AgentSessionInfo.state` | chuỗi | `setup` khi agent đang chờ lệnh setup, `running`, `waiting`, `done` khi hook báo agent xong lượt mà tiến trình còn chạy, `interrupted` khi hook báo lượt bị ngắt mà tiến trình còn chạy, `exited`, `stopped` khi người dùng bấm Dừng, hoặc `failed` |
| `AgentSessionInfo.health` | đối tượng hoặc null | Quan sát khi tiến trình còn sống và chưa yêu cầu dừng |
| `AgentSessionInfo.recovery` | `RecoveryAdvice` hoặc null | Khuyến nghị tại lần đọc này, null nếu không cần xử lý |
| `AgentLaunchFailure.error` | `ErrorBody` | Lỗi của lệnh mở hoặc tiếp tục phiên, giữ mã, thông điệp, gợi ý và nguyên nhân |
| `AgentLaunchFailure.meta` | `Meta` | Thông tin lần gọi lệnh |
| `AgentLaunchFailure.recovery` | `RecoveryAdvice` | Khuyến nghị sau khi lệnh mở hoặc tiếp tục trả lỗi |
| `RecoveryAdvice.action` | chuỗi | `retry_launch` cân nhắc thử lại lệnh mở, `review_launch` kiểm tra lỗi mở, `inspect_session` kiểm tra phiên còn sống, `review_failure` xem lỗi của phiên |
| `RecoveryAdvice.retry_delays_seconds` | mảng số nguyên | Các khoảng chờ còn lại tính bằng giây trước mỗi lần thử thủ công khi dò model, dùng chung theo địa chỉ trong cùng bộ quản lý agent, mảng rỗng khi không đề xuất thử lại |
| `RecoveryAdvice.requires_confirmation` | boolean | Luôn true. Mỗi lần chạy lại cần người dùng quyết định |
| `AgentHealth.runtime` | `RuntimeDiagnosis`, có thể thiếu | Chẩn đoán khi có mẫu tài nguyên macOS còn hiệu lực và đầy đủ |
| `RuntimeDiagnosis.activity` | chuỗi | `computing` khi CPU cao kèm tín hiệu mới, `busy_without_progress` khi CPU cao mà thiếu tín hiệu mới, `recent_activity`, `quiet`, `waiting_for_input`, `turn_done`, `stall_suspected`, `output_closed`, `unknown` |
| `RuntimeDiagnosis.sustained_cpu` | boolean hoặc null | CPU cao liên tiếp, null nếu chưa đo được CPU |
| `RuntimeDiagnosis.sustained_memory` | boolean | Bộ nhớ cao liên tiếp, độc lập với tiến độ |
| `AgentHealth.status` | chuỗi | `active`, `quiet` theo PTY, `working`, `long_running`, `stall_suspected` theo hook làm việc và PTY, `waiting_for_input`, `turn_done` theo hook khi lượt xong hoặc bị ngắt, `output_closed` khi luồng đọc kết thúc, `unknown` khi thiếu dữ liệu |
| `AgentHealth.sample_count` | số nguyên | Số mẫu làm việc đã hoàn tất đang giữ cho cấu hình này, từ 0 đến 16 |
| `AgentHealth.stall_after_seconds` | số nguyên | Ngưỡng nghi treo hiện tại tính bằng giây, từ 120 đến 600 |
| `AgentHealth.quiet_seconds` | số nguyên hoặc null | Số giây tròn từ lần nhận đầu ra PTY gần nhất hoặc khi mở luồng. Null khi thiếu dữ liệu PTY |
| `AgentHealth.hook_age_seconds` | số nguyên hoặc null | Tuổi sự kiện hook theo đồng hồ hệ thống, tính bằng giây tròn. Null khi thiếu hook hoặc đồng hồ lùi trước mốc sự kiện |
| `AgentSessionInfo.exit_code` | số nguyên hoặc null | Mã thoát agent |
| `AgentSessionInfo.running_seconds` | số nguyên | Số giây đã chạy, kể cả lúc chờ setup; dừng đếm khi tiến trình kết thúc |
| `AgentSessionInfo.error` | chuỗi hoặc null | Lỗi tiến trình hoặc đọc đầu ra |
| `AgentSessionInfo.source` | `hook` hoặc `guess` | Nguồn trạng thái hiện tại |
| `AgentSessionInfo.source_reason` | `no_hook`, `hook_unreadable` hoặc null | Mã lý do trạng thái được đoán; null khi hook báo |
| `AgentSessionInfo.source_error` | chuỗi tiếng Anh hoặc null | Nguyên nhân không đọc được tệp trạng thái |
| `AgentSessionInfo.question` | chuỗi hoặc null | Câu hỏi cần người dùng trả lời |
| `AgentSessionInfo.turn_error` | chuỗi hoặc null | Lý do lượt vừa rồi dừng vì lỗi API, như máy ngủ giữa câu trả lời. Đây không phải câu hỏi, nên vẫn giao việc tiếp được |
| `AgentSessionInfo.invalid_hook_lines` | số nguyên | Số dòng hook sai định dạng, thiếu mã Desk, không khớp phiên Desk đang quản lý, sai định dạng mã CLI, đến từ CLI khác họ, có trạng thái lạ hoặc có thời điểm trong tương lai hay cũ hơn trạng thái đã nhận của cùng phiên |
| `AgentSessionInfo.has_started` | đúng hoặc sai | Tiến trình agent đã được mở; sai khi đang chờ setup hoặc setup không thành công |
| `AgentSessionInfo.refuses_replaced_desk` | đúng hoặc sai | Tiến trình giữ phiên có chặn được yêu cầu trễ của một Desk đã bị thay không; sai với phiên do bản cũ giữ, xem [ADR-0028](../decisions/ADR-0028-session-host.md#tương-thích-giữa-các-bản) |
| `AgentSessionInfo.setup` | `WorktreeCommandInfo` hoặc null | Lệnh setup của phiên |
| `AgentSessionInfo.archive` | `WorktreeCommandInfo` hoặc null | Lần chạy archive gần nhất của phiên |
| `WorktreeCommandInfo.terminal` | số nguyên | Mã terminal chạy lệnh, dùng để mở tab và để dừng |
| `WorktreeCommandInfo.state` | `running`, `done`, `failed`, `stopped` hoặc `timed_out` | Trạng thái lệnh; `stopped` là người dùng dừng |
| `WorktreeCommandInfo.exit_code` | số nguyên hoặc null | Mã thoát; null khi đang chạy hoặc bị tín hiệu dừng |

### Hook trạng thái agent

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `HookEvent.session_id` | chuỗi tuỳ chọn | UUID phiên do CLI gửi trên stdin. Thiếu trường này vẫn nhận trạng thái. Không rõ họ CLI thì không ghi mã. Mã sai được thay bằng `[redacted]` khi ghi và bị đếm khi đọc, còn trạng thái vẫn được nhận |
| `HookEvent.session` | chuỗi | Mã phiên Desk truyền cho hook, dạng `<họ CLI>:<mã tiến trình Desk>-<số thứ tự>`; họ là `unknown` khi Desk không nhận ra chương trình |
| `HookEvent.event` | chuỗi | Một trong `working`, `tool_progress`, `waiting`, `turn_failed`, `done`, `interrupted`. `waiting` có thể kèm câu hỏi, `turn_failed` kèm lý do lượt dừng |
| `HookEvent.question` | chuỗi hoặc null | Câu hỏi của agent, hoặc lý do lượt dừng khi `event` là `turn_failed` |
| `HookEvent.at_ms` | số nguyên | Thời điểm hook ghi bản ghi, mili giây Unix |
| `HookStatus.agent` | `claude` hoặc `codex` | Agent có cấu hình hook |
| `HookStatus.status` | `installed`, `missing` hoặc `error` | Trạng thái đọc từ tệp cấu hình agent |
| `HookStatus.error` | chuỗi hoặc null | Nguyên nhân khi không đọc được cấu hình |
| `HookStatus.paths` | danh sách chuỗi | Các tệp cấu hình mà agent đang bật dùng, thư mục nhà viết là `~`. `installed` khi mọi tệp đều có đủ hook |
| `HookStatus.limitation` | chuỗi hoặc null | Vì sao không ghi hook báo lượt bị ngắt: agent quá cũ hoặc không đọc được phiên bản. Null khi chưa hỏi phiên bản |
| `UpdateStatus.enabled` | đúng hoặc sai | Kiểm tra bản mới đang bật, mặc định đúng |
| `UpdateStatus.current` | chuỗi | Phiên bản ứng dụng lấy từ Cargo |
| `UpdateStatus.checked_at_ms` | số nguyên hoặc null | Lúc kiểm xong tính bằng mili giây từ mốc Unix, null khi chưa kiểm |
| `UpdateStatus.latest` | chuỗi hoặc null | Số phiên bản từ tag hợp lệ, không có tiền tố v. Null khi chưa có kết quả, lỗi hoặc chưa có bản phát hành |
| `UpdateStatus.available` | đúng hoặc sai | Có bản ổn định mới hơn bản đang dùng |
| `UpdateStatus.reason` | chuỗi hoặc null | Nguyên nhân lần kiểm thất bại |
| `InboxState.items` | danh sách `InboxItem` | Tối đa 200 mục agent theo thứ tự thời gian và một mục bản mới chỉ ở bộ nhớ |
| `InboxState.dropped` | số nguyên | Số mục cũ đã bỏ vì vượt 200 |
| `InboxState.problems` | danh sách `ErrorBody` | Lỗi đang còn: tệp hộp tin hỏng hoặc không đọc, không ghi được; cài đặt hộp tin không dùng được |
| `InboxItem.id` | số nguyên | Mã mục agent tăng dần, 0 dành cho bản mới |
| `InboxItem.agent` | chuỗi | Tên agent. Mục bản mới để trống tên, cây và nhánh |
| `InboxItem.family` | `claude`, `codex`, `opencode`, `agy` hoặc null | Hãng của agent để vẽ logo; mục bản mới và mục lưu trước khi có trường này là null |
| `InboxItem.worktree` | đường dẫn | Cây của phiên |
| `InboxItem.branch` | chuỗi | Nhánh của cây lúc phiên bắt đầu |
| `InboxItem.version` | chuỗi tuỳ chọn | Số bản mới, chỉ có ở thông báo phát hành |
| `InboxItem.kind` | `waiting`, `done`, `failed` hoặc `release` | Bản mới hoặc phiên vừa chuyển sang chờ, xong với mã 0, hoặc lỗi. Phiên người dùng bấm Dừng không sinh mục |
| `InboxItem.at` | số nguyên | Lúc Desk thấy lần chuyển, mili giây từ mốc Unix |
| `InboxItem.read` | đúng hoặc sai | Đã đọc |
| `InboxItem.session` | số nguyên hoặc null | Mã phiên để mở tab; null khi phiên không còn trong danh sách lúc mở lại Desk hoặc thuộc Desk khác |
| `InboxSettings.waiting` | đúng hoặc sai | Có sinh mục khi agent chờ không; mặc định đúng |
| `InboxSettings.done` | đúng hoặc sai | Có sinh mục khi agent xong không; mặc định đúng |
| `InboxSettings.failed` | đúng hoặc sai | Có sinh mục khi agent lỗi không; mặc định đúng |
| `InboxSettings.muted_worktrees` | danh sách đường dẫn đầy đủ | Cây không sinh mục |
| `AgentSessionInfo.agent_session_id` | chuỗi hoặc null | UUID hợp lệ gần nhất Desk đã quan sát khi tiến trình còn sống. Giữ mã này sau khi dừng hoặc lỗi đến khi quên phiên hay đóng Desk. Dùng cùng `family` để ghép Lịch sử, ưu tiên hơn `resumed_from` |
| `AgentSessionInfo.resumed_from` | chuỗi hoặc null | Mã gốc dùng khi tiếp tục, giữ nguyên khi CLI đổi mã. Phiên mới có giá trị null |
| `AgentSessionInfo.resumed_title` | chuỗi hoặc null | Tiêu đề phiên cũ, đã che bí mật |
| `PastSessionList.sessions` | danh sách `PastSession` | Phiên cũ khớp truy vấn, mới nhất trước, tối đa 500 |
| `PastSessionList.total` | số nguyên | Số phiên cũ trong hai vùng thư mục được phép, trước khi lọc |
| `PastSessionList.capped` | số nguyên | Số phiên khớp nhưng không trả vì quá giới hạn |
| `PastSessionList.partly_searched` | số nguyên | Số phiên chỉ tìm được một phần nội dung vì quá dài |
| `PastSessionList.elsewhere` | số nguyên | Số bản ghi của thư mục ngoài hai vùng, chỉ đọc phần đầu tệp |
| `PastSessionList.subagents` | số nguyên | Số bản ghi của agent phụ, không hiện |
| `PastSessionList.empty` | số nguyên | Số bản ghi chưa có lượt nào |
| `PastSessionList.sources` | danh sách `TranscriptSource` | Nơi đã đọc |
| `PastSessionList.skipped` | danh sách `SkippedTranscript` | Tệp hoặc thư mục không đọc được |
| `TranscriptSource.agent` | `claude` hoặc `codex` | Agent ghi bản ghi |
| `TranscriptSource.path` | chuỗi | Thư mục bản ghi, bắt đầu bằng `~` |
| `TranscriptSource.files` | số nguyên | Số tệp bản ghi tìm thấy, gồm của agent phụ |
| `SkippedTranscript.path` | chuỗi | Đường dẫn, bắt đầu bằng `~` |
| `SkippedTranscript.reason` | `damaged`, `too_large`, `unknown_format` hoặc `unreadable` | Lý do bỏ qua |
| `SkippedTranscript.detail` | chuỗi | Nguyên nhân cụ thể, như số dòng hỏng hoặc cỡ tệp |
| `PastSession.id` | UUID | Mã phiên do agent cấp |
| `PastSession.agent` | `claude` hoặc `codex` | Agent đã chạy phiên |
| `PastSession.provider` | chuỗi | Nhà cung cấp của agent |
| `PastSession.title` | chuỗi | Tên có sẵn trong bản ghi, không có thì câu hỏi đầu; đã che bí mật, có thể rỗng |
| `PastSession.folder` | đường dẫn | Thư mục làm việc của phiên |
| `PastSession.folder_exists` | đúng hoặc sai | Thư mục còn và vẫn nằm trong hai vùng |
| `PastSession.worktree` | đường dẫn hoặc null | Worktree git chứa thư mục; null khi không có |
| `PastSession.branch` | chuỗi hoặc null | Nhánh trong bản ghi sau khi che bí mật |
| `PastSession.last_active_at` | số nguyên | Lần hoạt động cuối, mili giây từ mốc Unix |
| `PastSession.turns` | số nguyên | Số lượt; các đoạn liền nhau của agent tính là một lượt |
| `PastSession.excerpt` | chuỗi hoặc null | Đoạn nội dung quanh chỗ khớp; null khi chỉ khớp tên |
| `PastSessionPage.session` | `PastSession` | Phiên đang xem |
| `PastSessionPage.path` | chuỗi | Tệp bản ghi, bắt đầu bằng `~` |
| `PastSessionPage.turns` | danh sách `Turn` | Tối đa 20 lượt, cũ trước mới sau |
| `PastSessionPage.earlier_turns` | số nguyên | Số lượt đứng trước trang này |
| `PastSessionPage.redacted_lines` | số nguyên | Số dòng bị che trong lời thoại, tiêu đề và nhánh. Không đếm lại lời thoại khi dùng làm tiêu đề |
| `PastSessionPage.hidden_items` | số nguyên | Số mục không hiện: lệnh công cụ, suy luận, ảnh, nội dung hệ thống |
| `PastSessionPage.unread_lines` | số nguyên | 1 khi dòng cuối đang ghi dở, không thì 0 |
| `UsageReport.read_at` | số nguyên | Lúc đọc xong, mili giây từ mốc Unix |
| `UsageReport.rows` | danh sách `UsageRow` | Token đã gộp theo 15 phút, model, worktree và phiên; 60 ngày gần nhất |
| `UsageReport.sources` | danh sách `UsageSource` | Mọi nguồn, kể cả nguồn đang tắt |
| `UsageReport.quotas` | danh sách `UsageQuota` | Ảnh chụp hạn mức mới nhất theo nguồn, phạm vi, loại gói và độ dài cửa sổ |
| `UsageRow.at` | số nguyên | Lần ghi cuối trong khoảng 15 phút, mili giây từ mốc Unix |
| `UsageRow.agent` | `claude` hoặc `codex` | Agent đã chạy |
| `UsageRow.model` | chuỗi | Tên model trong nhật ký, `unknown` khi không có |
| `UsageRow.repo` | chuỗi hoặc null | Tên repo; null khi chưa gán được |
| `UsageRow.branch` | chuỗi hoặc null | Nhánh; null khi chưa gán được |
| `UsageRow.folder` | chuỗi hoặc null | Tên thư mục của phiên chưa gán, không kèm đường dẫn; `~` khi là thư mục nhà; null khi đã có `repo` hoặc nhật ký không ghi |
| `UsageRow.session` | chuỗi | Mã phiên do agent cấp |
| `UsageRow.fresh` | số nguyên | Đầu vào không lấy từ cache và không tính ở `cache_write` |
| `UsageRow.cache_read` | số nguyên | Đầu vào đọc lại từ cache |
| `UsageRow.cache_write` | số nguyên hoặc null | Đầu vào được ghi vào cache; null khi nguồn không tách riêng khỏi `fresh` |
| `UsageRow.output` | số nguyên | Đầu ra, gồm cả suy nghĩ |
| `UsageRow.thinking` | số nguyên hoặc null | Phần suy nghĩ trong `output`; null khi nguồn không ghi |
| `UsageSource.agent` | chuỗi | Agent của nguồn |
| `UsageSource.provider` | chuỗi | Nhà cung cấp của agent |
| `UsageSource.path` | chuỗi | Thư mục nhật ký, bắt đầu bằng `~` |
| `UsageSource.enabled` | đúng hoặc sai | Người dùng đã cho đọc |
| `UsageSource.files` | số nguyên | Số tệp đã đọc |
| `UsageSource.duplicates` | số nguyên | Số đường dẫn trùng một tệp đã đếm |
| `UsageSource.older_files` | số nguyên | Số tệp không đổi trong 60 ngày nên không đọc |
| `UsageSource.unread_lines` | số nguyên | Số dòng không đọc được |
| `UsageSource.skipped` | danh sách `SkippedTranscript` | Tệp hoặc thư mục không đọc được |
| `UsageQuota.scope` | chuỗi | Phạm vi của ảnh chụp Codex, default nếu thiếu mã |
| `UsageQuota.plan` | chuỗi hoặc null | Gói ghi trong ảnh chụp nếu nhận diện được, độc lập với tài khoản đang đăng nhập |
| `UsageQuota.agent` | chuỗi | Agent có hạn mức |
| `UsageQuota.window_minutes` | số nguyên | Độ dài cửa sổ, phút |
| `UsageQuota.used_percent` | số từ 0 tới 100 | Phần đã dùng tại lúc chụp |
| `UsageQuota.resets_at` | số nguyên | Giờ đặt lại, mili giây từ mốc Unix |
| `UsageQuota.seen_at` | số nguyên | Giờ của ảnh chụp, mili giây từ mốc Unix |
| `SharedServer.name` | chuỗi | Tên server trong mục `mcp_servers` của tệp cài đặt |
| `SharedServer.connection` | `McpConnection` | `kind` là `command` kèm `program`, `arguments`, hoặc `url` kèm `url`, `transport`; chỉ nằm trong tệp cài đặt |
| `SharedServer.environment` | bảng tên và giá trị | Biến môi trường của server; không gửi cho trang |
| `SharedServer.headers` | bảng tên và giá trị | Header của server; không gửi cho trang |
| `SharedServer.disabled_agents` | danh sách chuỗi | Agent đã tắt server này; agent không có tên thì bật |
| `SharedServer.repos` | bảng đường dẫn và đúng/sai | Repo đã được đặt bật hoặc tắt |
| `SharedServer.includes_new_repos` | đúng hoặc sai | Repo chưa có trong `repos` có được bật hay không |
| `SharedServer.last_check` | `McpCheck`, có thể không có | Lần kiểm gần nhất |
| `SharedServer.other` | bảng JSON | Mục khác của server, giữ nguyên khi lưu |
| `McpList.flow_mcp` | `FlowMcp` | Mục FLOW có sẵn, tách khỏi cấu hình dán |
| `FlowMcp.access` | danh sách `DeskAccess` | Quyền MCP của từng repo đọc được trong thư mục đang mở |
| `DeskAccess.root` | chuỗi | Đường dẫn repo gốc |
| `DeskAccess.level` | `none`, `local`, `standard`, `extended`, `unreadable` | Chưa cấp hoặc đã thu hồi, Local Only, Tiêu chuẩn, Mở rộng, hoặc không đọc được |
| `DeskAccess.worktrees` | `inactive`, `confirm`, `enabled`, `unknown` | Không áp dụng, cần xác nhận lại, áp dụng, hoặc chưa xác định. Đây là phạm vi quyền của repo. Từng phiên còn phải qua kiểm tra thư mục và liên kết Git |
| `DeskAccess.harness` | chuỗi, nếu có | Đường dẫn Harness đã kiểm để giữ cấu hình khi người dùng cấp lại qua CLI |
| `DeskAccess.problem` | chuỗi, nếu có | Vì sao không đọc được quyền, chỉ có khi `level` là `unreadable` |
| `McpAccess.access` | danh sách `DeskAccess` | Quyền từng repo trong thư mục đang mở, do `read_mcp_access` trả |
| `McpAccess.unread_repos` | danh sách đường dẫn và lý do | Repo trong thư mục đang mở mà Git không đọc được |
| `FlowMcp.worktree_repos` | danh sách chuỗi | Repo đang mở có quyền chia sẻ với worktree Desk |
| `McpList.servers` | danh sách `McpServer` | Server dùng chung đọc được |
| `McpList.broken` | danh sách `BrokenServer` | Mục hỏng trong tệp cài đặt, được giữ nguyên |
| `McpList.agents` | danh sách `McpAgent` | Agent có thể bật server |
| `McpList.repos` | danh sách chuỗi | Đường dẫn các repo trong thư mục đang mở |
| `McpList.unread_repos` | danh sách `UnreadableRepository` | Repo không đọc được |
| `McpList.agent_own` | danh sách `AgentOwnServer` | Server khai báo chung trong cấu hình của Claude và Codex |
| `McpList.agent_own_unread` | danh sách `UnreadAgentServer` | Tệp hoặc mục của agent không đọc được |
| `McpList.agent_own_in_projects` | số nguyên | Số server Claude khai báo riêng theo dự án, chỉ được đếm |
| `McpServer.name` | chuỗi | Tên server |
| `McpServer.connection` | `ShownConnection` | Lệnh hoặc URL đã che bí mật |
| `McpServer.environment` | danh sách chuỗi | Tên biến môi trường, không có giá trị |
| `McpServer.headers` | danh sách chuỗi | Tên header, không có giá trị |
| `McpServer.agents` | danh sách chuỗi | Agent đang bật server |
| `McpServer.blocked_agents` | danh sách `BlockedAgent` | Agent không nhận được server này |
| `McpServer.repos` | danh sách chuỗi | Repo đang mở có bật server |
| `McpServer.includes_new_repos` | đúng hoặc sai | Repo thêm sau có được bật hay không |
| `McpServer.last_check` | `McpCheck` hoặc null | Lần kiểm gần nhất; null khi chưa kiểm |
| `BlockedAgent.agent` | chuỗi | Tên agent |
| `BlockedAgent.reason` | chuỗi | `no_server_flag` hoặc `event_stream` |
| `BrokenServer.name` | chuỗi hoặc null | Tên của mục hỏng, null khi không đọc được tên |
| `BrokenServer.reason` | chuỗi | Lý do không đọc được |
| `McpAgent.name` | chuỗi | Tên agent |
| `McpAgent.provider` | chuỗi | Nhà cung cấp agent |
| `McpAgent.family` | `claude`, `codex`, `opencode`, `agy` hoặc null | Họ agent theo tên tệp chương trình, dùng để chọn logo; null khi FLOW không nhận ra |
| `AgentOwnServer.name` | chuỗi | Tên server trong cấu hình agent |
| `AgentOwnServer.connection` | `ShownConnection` | Lệnh hoặc URL đã che bí mật |
| `AgentOwnServer.environment` | danh sách chuỗi | Tên biến môi trường, không có giá trị |
| `AgentOwnServer.headers` | danh sách chuỗi | Tên header, không có giá trị |
| `AgentOwnServer.ignored` | danh sách chuỗi | Tên các phần FLOW không giữ được |
| `AgentOwnServer.is_shared` | đúng hoặc sai | FLOW đã có server này |
| `AgentOwnServer.declared_in` | danh sách `AgentConfigFile` | Các tệp khai báo cùng server |
| `AgentConfigFile.agent` | chuỗi | `claude` hoặc `codex` |
| `AgentConfigFile.path` | chuỗi | Đường dẫn tệp cấu hình, rút gọn bằng `~` |
| `UnreadAgentServer.path` | chuỗi | Tệp cấu hình chứa mục hỏng |
| `UnreadAgentServer.name` | chuỗi hoặc null | Tên mục; null khi cả tệp không đọc được |
| `UnreadAgentServer.problem` | chuỗi | Một lý do server MCP không đọc được |
| `UnreadAgentServer.detail` | chuỗi hoặc null | Lỗi gốc khi đọc tệp |
| `McpMove.name` | chuỗi | Tên server trong FLOW sau khi chuyển |
| `McpMove.backups` | danh sách chuỗi | Đường dẫn các bản sao lưu đã ghi |
| `McpMove.list` | `McpList` | Danh sách sau khi chuyển |
| `McpCheck.state` | chuỗi | `ready`, `needs_sign_in`, `command_missing`, `unreachable` hoặc `failed` |
| `McpCheck.reason` | chuỗi hoặc null | Nguyên nhân, đã che giá trị bí mật; null khi chạy được |
| `McpCheck.checked_at_ms` | số nguyên | Thời điểm kiểm, Unix mili giây |
| `McpPaste.found` | danh sách `FoundServer` | Server đọc được từ phần dán |
| `McpPaste.unread` | danh sách `UnreadServer` | Mục không đọc được |
| `McpPaste.problem` | chuỗi hoặc null | Lý do cả phần dán không đọc được |
| `FoundServer.name` | chuỗi | Tên sẽ dùng khi thêm |
| `FoundServer.connection` | `ShownConnection` | Lệnh hoặc URL đã che bí mật |
| `FoundServer.environment` | danh sách chuỗi | Tên biến môi trường, không có giá trị |
| `FoundServer.headers` | danh sách chuỗi | Tên header, không có giá trị |
| `FoundServer.ignored` | danh sách chuỗi | Tên các phần FLOW không giữ được |
| `FoundServer.is_added` | đúng hoặc sai | Đã có server cùng tên hoặc cùng kết nối |
| `UnreadServer.name` | chuỗi hoặc null | Tên mục, nếu có |
| `UnreadServer.line` | số nguyên hoặc null | Số dòng trong phần dán, nếu có |
| `UnreadServer.problem` | chuỗi | Một lý do server MCP không đọc được |
| `ShownConnection.kind` | `command` hoặc `url` | Kiểu kết nối |
| `ShownConnection.text` | chuỗi | Dòng lệnh hoặc URL đã che bí mật |
| `ShownConnection.destination` | `kind` là `local`, `outside` kèm `hosts`, hoặc `unknown` | Nơi server nhận dữ liệu |
| `Turn.speaker` | `user` hoặc `agent` | Người nói |
| `Turn.text` | chuỗi | Lời nói, đã che bí mật |
| `Turn.at` | số nguyên | Thời điểm, mili giây từ mốc Unix |
| `Turn.omitted_characters` | số nguyên | Số ký tự đầu bị cắt khi lượt quá dài |
| `BranchStatus.worktree` | đường dẫn | Cây được theo dõi |
| `BranchStatus.start` | `BranchPoint` hoặc null | Điểm xuất phát của cây; null khi không chụp được |
| `BranchStatus.current` | `BranchPoint` hoặc null | Nhánh và commit hiện tại; null khi không đọc được |
| `BranchStatus.changed_files` | số nguyên | Số tệp đang thay đổi |
| `BranchStatus.files` | danh sách `ChangedFile` | Tệp chưa commit và tệp đổi từ điểm xuất phát, mới nhất trước, tối đa 500 |
| `BranchStatus.files_omitted` | số nguyên | Số mục không nêu tên: thư mục, hoặc vượt giới hạn |
| `BranchStatus.secrets` | danh sách chuỗi | Tệp giống secret chưa bị ignore, xuất hiện từ khi agent đầu tiên chạy trong cây hoặc còn untracked |
| `BranchStatus.files_error` | `ErrorBody` hoặc null | Lý do không đọc được danh sách tệp; khi có lỗi thì `files` rỗng |
| `ChangedFile.path` | chuỗi | Đường dẫn tính từ worktree |
| `ChangedFile.status` | chuỗi | Cùng giá trị với `DiffFile.status` |
| `ChangedFile.changed_at` | số nguyên | Giờ đổi, mili giây từ mốc Unix; tệp bị xoá thì là lúc phát hiện |
| `ChangedFile.sessions` | danh sách số nguyên | Mã các phiên được gán: đã xác minh khi nhật ký giải thích được mọi thay đổi, còn lại theo giờ sửa; rỗng là không gán agent |
| `BranchStatus.trail` | `BranchTrail` hoặc null | Lịch sử nhánh từ điểm xuất phát; null khi chưa đọc hoặc không đọc được |
| `BranchStatus.error` | `ErrorBody` hoặc null | Lý do không chụp hoặc không đọc được |
| `BranchPoint.branch` | chuỗi hoặc null | Nhánh; null nếu tách rời |
| `BranchPoint.head` | chuỗi | SHA của HEAD |
| `WorktreeList.worktrees` | danh sách `WorktreeChoice` | Worktree của các repo trong thư mục đang mở |
| `WorktreeList.unreadable` | danh sách `UnreadableRepository` | Repo không đọc được |
| `WorktreeList.skipped` | số nguyên | Số liên kết tượng trưng không đi theo |
| `WorktreeChoice.id` | chuỗi hoặc null | Mã worktree: đường dẫn tính từ thư mục đang mở, `.` là chính thư mục đó; đường dẫn đầy đủ khi nằm trong thư mục worktree đã chọn; null khi nằm ngoài cả hai hoặc không còn trên đĩa |
| `WorktreeChoice.kind` | `git` hoặc `folder` | Repo git hoặc thư mục thường |
| `WorktreeChoice.path` | chuỗi | Đường dẫn đầy đủ để hiển thị |
| `WorktreeChoice.repository` | chuỗi | Tên thư mục của worktree gốc |
| `WorktreeChoice.base_branch` | chuỗi hoặc null | Nhánh của worktree gốc |
| `WorktreeChoice.branch` | chuỗi hoặc null | Nhánh; null nếu tách rời |
| `WorktreeChoice.changed` | số nguyên | Số tệp đã theo dõi có thay đổi chưa commit |
| `WorktreeChoice.untracked` | số nguyên | Như `Worktree.untracked` |
| `WorktreeChoice.upstream` | chuỗi hoặc null | Nhánh remote đang theo, như `origin/main`; chưa đặt upstream thì là nhánh cùng tên đã có trên remote; null khi nhánh chỉ có trên máy |
| `WorktreeChoice.is_upstream_gone` | đúng hoặc sai | Nhánh remote đang theo đã bị xoá, theo lần fetch gần nhất |
| `WorktreeChoice.ahead` | số nguyên | Số commit chưa có ở `upstream`, theo lần fetch gần nhất |
| `WorktreeChoice.behind` | số nguyên | Số commit của `upstream` chưa có ở đây, theo lần fetch gần nhất |
| `FolderChanges.files` | danh sách `ChangedFile` | Tệp có giờ sửa sau khi agent đầu tiên bắt đầu trong thư mục thường |
| `FolderChanges.omitted` | bảng lý do → số | Mục bị bỏ theo bộ lọc đọc tệp hiện có |
| `FolderChanges.capped` | số nguyên | Tệp đổi vượt giới hạn hiển thị |
| `FolderChanges.agents` | số nguyên | Agent đang dùng chung thư mục |
| `UnreadableRepository.path` | chuỗi | Đường dẫn repo |
| `UnreadableRepository.reason` | chuỗi | Lý do không đọc được |
| `FolderListing.entries` | danh sách `FolderEntry` | Mục trực tiếp trong một thư mục, theo luật bỏ qua của repo |
| `FolderListing.omitted` | số nguyên | Số mục không liệt kê vì `.gitignore` hoặc là liên kết tượng trưng |
| `FolderEntry.name` | chuỗi | Tên tệp hoặc thư mục |
| `FolderEntry.is_folder` | đúng hoặc sai | Là thư mục |
| `FolderEntry.skipped` | chuỗi hoặc null | Lý do FLOW không đọc mục này |
| `FileList.paths` | danh sách chuỗi | Đường dẫn tệp tính từ worktree, xếp theo tên, tối đa 20.000 |
| `FileList.omitted` | bảng lý do → số | Số mục không hiện theo `OmitReason`; một thư mục tính là một mục, chưa đếm tệp bên trong |
| `FileList.capped` | số nguyên | Số tệp vượt giới hạn nên không trả về |

### `flow.worktree.toml`

Tệp nằm ở gốc repo. Các trường `setup`, `archive`, `copy` và `shared` có thể bỏ; `startup` mặc định là `wait`.

```toml
setup = "npm ci"
archive = "npm run archive"
copy = [".env.local", "config/local.json"]
shared = ["node_modules"]
startup = "wait"
```

Đường dẫn trong `copy` và `shared` là tương đối với gốc repo. Đường dẫn tuyệt đối và thành phần `..` bị từ chối.

### Kênh tìm dần

Kênh IPC `search_stream` nhận `request` gồm `query_id`, `query`, `limit`, `cursor` và `options`. Sự kiện `batch` mang các hit đầu tiên, `complete` mang lớp bọc `Success` cùng metadata và cảnh báo, còn `cancelled` báo truy vấn đã dừng.

### Kênh hỏi mã

Lệnh `read_harness_status` trả trạng thái FLOW Harness của repo đang mở. `state` là `missing`, `not_initialised`, `unsupported`, `failed` hoặc `ready`. `version` là phiên bản chương trình báo, không có khi `missing` hoặc `failed`. `reason` là nguyên nhân khi `failed`, đã che secret. `rules` là số luật trả cho repo khi `ready`.

Kênh IPC `ask_stream` nhận `root` là đường dẫn thư mục đã mở lúc soạn câu hỏi, `output` là kênh sự kiện và `request` gồm `query_id`, `question`, `worktree`, `server`, `harness`, `budget_tokens` và `excerpts`. Lõi từ chối hai số cuối khi ngoài khoảng cho phép, không tự thay bằng giá trị khác. Desk đối chiếu `root` với thư mục đang mở trước khi tìm cây và từ chối nếu đã đổi thư mục. Trang không được dùng trường này để mở đường dẫn. Lịch sử và bản nháp trong bộ nhớ tách theo cặp `root` và `worktree`. `harness` là công tắc dùng luật và ghi nhớ của FLOW Harness. `server` phải là địa chỉ loopback. Sự kiện `step` mang một `Step`, `complete` mang lớp bọc `Success` của `AskReport` trong `answer`, kèm `project` là số luật, kế hoạch và ghi nhớ đã đưa vào lời nhắc (`rules`, `plans`, `memory`), còn `cancelled` báo câu hỏi đã dừng. `cancel_ask` nhận `query_id` và ngắt kết nối đang chờ model. Mỗi lúc chỉ có một câu chạy.

Lệnh IPC `model_state` nhận `server`, cũng phải là địa chỉ loopback, và trả `state` là `ready`, `loading`, `unreachable` hoặc `failed`. Hai trạng thái sau kèm `reason`.

| Trường | Kiểu | Ý nghĩa |
|---|---|---|
| `Step.tool` | chuỗi | `search`, `grep`, `outline`, `read`, `answer` khi phải soạn lại hoặc hết lượt đọc, `check` khi đối chiếu trích dẫn |
| `Step.target` | chuỗi | Từ cần tìm hoặc đường dẫn, tối đa 200 ký tự; rỗng với `answer` và `check` |
| `ProjectContext.rules` | số | Luật dự án đã đưa vào lời nhắc, không tính phần bị bỏ vì hết chỗ |
| `ProjectContext.plans` | số | Kế hoạch đã đưa vào lời nhắc |
| `ProjectContext.memory` | số | Ghi nhớ đã đưa vào lời nhắc |

### Tham số trang gửi lên

| Tham số | Nghĩa |
|---|---|
| `search_stream.request.options` | `case`, `word`, `regex`, và `scope`: danh sách mã worktree, vắng là cả thư mục đang mở |
| `change` của `save_agent_launch` | `kind` là `agent`, kèm toàn bộ cách chạy của một agent, hoặc `all_agents` kèm `permission` | Thay đổi cần người dùng xác nhận; biến môi trường có `value` null thì giữ giá trị đang lưu |
| `path` của `close_path_to_agents`, `open_path_to_agents` | Nơi trong thư mục nhà, có hoặc không có `~/` ở đầu. Mở lại cần người dùng xác nhận |
| `text`, `names` của `add_mcp_servers` | Phần người dùng dán và tên các server được chọn; lõi đọc lại phần dán rồi mới hỏi xác nhận |
| `change` của `change_mcp_server` | `kind` là `agent`, `repo` hoặc `new_repos`, kèm `enabled` |
| `name`, `agent` của `move_agent_mcp_server` | Tên server và agent đang khai báo nó |
| `EnvironmentChange.name` | chuỗi | Tên biến môi trường trong `change` |
| `EnvironmentChange.value` | chuỗi hoặc null | Giá trị mới; null thì giữ giá trị đang lưu |
| `place` của `create_agent_session` | `kind` là `new_worktree`, kèm `name` và `base`, hoặc `here` để chạy trong cây có sẵn |
| `mode`, `branch` của `read_diff` | `mode` là một giá trị của `DiffMode`; `branch` là tên nhánh cục bộ, vắng thì đọc cây đang có |
| `picks` của `stage_changes`, `unstage_changes`, `discard_changes` | Mỗi mục có `path`, `old_path` và `lines`; `lines` null là cả tệp, ngược lại `removed` và `added` là các cặp số dòng và nội dung |
| `id` của `undo_discard` | Mã do `discard_changes` hoặc `resolve_conflict` trả về. Trả danh sách `UnrestoredFile`; rỗng là đã trả lại hết. Còn tệp thì mã đó vẫn dùng lại được cho các tệp này |
| `commits` của `read_commit_agents` | Mã commit đầy đủ. Trả danh sách `commit`, `agents` là mã phiên có dòng Desk đã xác minh trong commit đó, và `is_read` là false khi diff vượt giới hạn; commit không có dòng của phiên nào thì không nằm trong danh sách |
| `path`, `revision`, `solution` của `resolve_conflict` | Tệp, `Conflict.revision` vừa xem và cách giải quyết: `hunks` kèm `takes` cho từng khối (`current`, `incoming`, `both` hoặc `text`), hoặc `side` cho cả tệp |
| `staged_revision` của `unstage_changes` | Mã của HEAD và phần đã stage khi xem. Nếu phần đã stage đổi, đọc lại trước khi bỏ stage. |
| `message`, `branch`, `staged_revision`, `picks`, `amend` của `commit_changes` | Nội dung commit, nhánh và mã nội dung đã stage người dùng vừa xem; `picks` là phần stage thêm ngay trước khi commit, rỗng thì commit đúng phần đã stage; `amend` là sửa commit cuối, `message` rỗng thì giữ nội dung cũ |
| `action`, `branch`, `confirmed` của `run_git_action` | Việc cần làm theo `kind`, nhánh người dùng vừa xem, và đã xác nhận khi có agent đang chạy hay chưa. Trả `state` là `done`, `conflicted`, `agents_running` kèm `agents`, hoặc `loses_commits` kèm `commits` là số commit chỉ có ở nhánh sắp xoá, hoặc `new_commits` kèm `commits` là số commit chưa hiện khiến sync dừng trước khi push. `push` và `sync` mang nhánh riêng của chúng trong `action` |
| `path`, `limit`, `all_branches` của `read_history` | Đường dẫn cần lọc hoặc null, số commit tối đa cần đọc (trần 2.000), và có đọc mọi nhánh cục bộ và remote hay chỉ nhánh đang đứng |
| `commit`, `ignores_whitespace` của `read_commit` | Mã commit đầy đủ và có bỏ qua khoảng trắng khi so hay không |
| `wanted` của `create_pull_request` | `branch` người dùng vừa xem, `base`, `title`, `body` và `is_draft`; trả số PR |
| `number`, `head`, `method` của `merge_pull_request` | Số PR, mã commit người dùng vừa xem và cách merge |
| `number`, `checks` của `open_pull_request` | Số PR cần mở trong trình duyệt; `checks` kèm `page` thì mở trang job, không phải trang job của repo thì mở danh sách check của PR |
| `path` của `read_blame` | Đường dẫn trong repo |
| `path`, `version` của `read_version` | Đường dẫn trong repo và bản cần đọc: `kind` là `worktree`, `staged`, `head`, `branch` kèm `branch`, hoặc `commit` kèm `commit` |
| `path`, `before`, `after`, `ignores_whitespace` của `read_file_diff` | Tệp và hai bản cần so, cùng kiểu với `version` của `read_version`; `before` null là so với cây rỗng. Trả `DiffReport` của riêng tệp đó |
| `paths` của `ignore_files` | Các đường dẫn cần thêm vào `.gitignore` ở gốc cây; tệp đang track thì bỏ khỏi index |
| `worktree`, `path` của `reveal_file` | Tệp cần chỉ ra trong Finder; tệp phải có thật trong cây |
| `path`, `version` của `read_image` | Như `read_version`; trả `ShownImage`, hoặc null khi bản đó không có tệp |
| `server`, `staged_revision` của `draft_commit_message` | Địa chỉ model loopback và mã phần đã stage người dùng vừa xem; `stop_commit_draft` dừng lần soạn đang chạy |
| `output` của `watch_branches` | Kênh nhận danh sách `BranchStatus` ngay khi gọi và mỗi khi có thay đổi |
| `enabled` của `set_update_checks` | Lưu `update_checks` bằng false khi tắt, bỏ khoá khi bật. `read_update_settings`, `check_for_updates` và `open_release` không nhận tham số |
| `enabled` của `set_connection_checks` | Lưu `connection_checks` bằng true khi bật, bỏ khoá khi tắt; trả `Connection` |
| `enabled` của `set_pull_watch` | Lưu `pull_watch` bằng false khi tắt, bỏ khoá khi bật; trả giá trị vừa lưu như `read_pull_watch` |
| `commits` của `read_commit_checks` | Tối đa 100 mã commit đầy đủ; mã chưa push bị loại trước khi hỏi GitHub. Công tắc tắt thì trả danh sách rỗng, `poll_pull_request` trả null |
| `output` của `watch_inbox` | Kênh nhận `InboxState` ngay khi gọi và mỗi khi có thay đổi |
| `ids` của `mark_inbox_read` | Mã các mục chuyển sang đã đọc; mã không còn thì bỏ qua |
| `settings` của `save_inbox_settings` | Toàn bộ `InboxSettings`, lưu dưới khoá `inbox` của tệp cài đặt; chỉ ghi mục khác mặc định |
| `name`, `value` của `save_interface` | Tên và giá trị một phần bố cục, lưu dưới khoá `interface` của tệp cài đặt; `null` là xoá |
| `text` của `hide_secrets` | Nguyên nhân lỗi giao diện trước khi hiện; trả cùng văn bản với dòng có thể chứa secret thay bằng `[redacted]` |
| `settings["appearance.language"]` | Ngôn ngữ giao diện: `en` hoặc `vi`. Không có khoá hoặc giá trị lạ là `en` |

### Lớp bọc chung

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `SearchSuccess.result` | `Success` | Các trường kết quả của `search` được xuất thẳng ở cấp ngoài cùng |
| `SearchSuccess.model_terms` | danh sách chuỗi, có thể không có | Những từ mới sau khi tách và rút gọn định danh của model, chỉ có với `search --rewrite` |
| `Success.data` | theo lệnh | Dữ liệu của lệnh |
| `Success.meta` | `Meta` | Thông tin về lần chạy |
| `Success.warnings` | danh sách `Warning` | Điều cần biết dù lệnh thành công |
| `Failure.error` | `ErrorBody` | Lỗi |
| `Failure.meta` | `Meta` | Thông tin về lần chạy |
| `ErrorBody.code` | chuỗi | Mã lỗi cố định |
| `ErrorBody.message` | chuỗi | Câu mô tả cho người đọc, có thể đổi câu chữ |
| `ErrorBody.hint` | chuỗi hoặc null | Việc nên làm tiếp |
| `ErrorBody.causes` | danh sách chuỗi | Nguyên nhân, từ gần đến gốc |
| `Warning.code` | chuỗi | Mã cảnh báo cố định |
| `Warning.message` | chuỗi | Câu mô tả cho người đọc |
| `Meta.schema_version` | số nguyên | Phiên bản của chuẩn đầu ra |
| `Meta.tool_version` | chuỗi | Phiên bản chung của lõi, CLI và Desk từ `workspace.package.version`, độc lập với phiên bản chuẩn đầu ra |
| `Meta.command` | chuỗi | Lệnh đã chạy |
| `Meta.request_id` | chuỗi | Mã nối kết quả với log |
| `Meta.generated_at` | chuỗi | Giờ UTC theo RFC 3339 |
| `Meta.duration_ms` | số nguyên | Thời gian chạy, mili giây |
| `Meta.workspace` | `WorkspaceSummary`, có thể vắng | Có khi lệnh thành công |
| `Meta.page` | `Page`, có thể vắng | Có khi dữ liệu phân trang |
| `WorkspaceSummary.files` | số nguyên | Số tệp đọc được |
| `WorkspaceSummary.skipped` | bảng lý do và số lượng | Tệp và thư mục không đọc; thư mục đếm là một |
| `WorkspaceSummary.redacted_lines` | số nguyên | Số dòng đã che trong kho và dữ liệu Harness được đọc |
| `WorkspaceSummary.redacted_lines_exact` | đúng hoặc sai | Cho biết số dòng bị che đã đầy đủ hay mới là cận dưới |
| `Page.limit` | số nguyên | Số mục tối đa được yêu cầu |
| `Page.returned` | số nguyên | Số mục trong trang này |
| `Page.total` | số nguyên | Tổng số mục |
| `Page.total_exact` | đúng hoặc sai | Cho biết `total` là tổng chính xác hay cận dưới đã biết |
| `Page.has_more` | đúng hoặc sai | Còn trang sau hay không |
| `Page.next_cursor` | chuỗi hoặc null | Con trỏ trang sau |
| `ContextReport.harness` | trạng thái Harness | Trạng thái và luật đọc được |
| `ContextReport.context` | `ContextPack` | Gói ngữ cảnh |
| `DoctorReport.machine` | `Machine` | Phần cứng |
| `DoctorReport.runtimes` | danh sách `Runtime` | Runtime đã tìm |
| `DoctorReport.model_server` | trạng thái máy chủ model | Kèm `reason` khi không sẵn sàng |
| `DoctorReport.harness` | trạng thái Harness | Trạng thái và phiên bản |

### Hỏi đáp

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `AskReport.status` | chuỗi | `answered` hoặc `insufficient` |
| `AskReport.statements` | danh sách `Statement` | Các ý đã có bằng chứng |
| `AskReport.unverified_reasons` | danh sách các nhóm mã | Danh sách mã hợp lệ ở schema ask. Mỗi nhóm nêu lý do loại của một ý theo thứ tự trong `unverified` |
| `AskReport.unverified` | danh sách chuỗi | Các ý không có trích dẫn hợp lệ hoặc bị đánh giá là thiếu căn cứ |
| `AskReport.sources` | danh sách chuỗi | Khoảng dòng liên tục đã hiển thị đủ |
| `AskReport.searched` | danh sách chuỗi | Truy vấn BM25 và chuỗi đã tìm |
| `AskReport.read_steps` | số | Số thao tác đọc đã thử |
| `AskReport.tool_errors` | số | Số lần gọi công cụ lỗi |
| `AskReport.limits` | danh sách chuỗi | Các trần đã chạm khi đọc, sửa hoặc đối chiếu |
| `AskReport.missing` | danh sách chuỗi | Các phần câu hỏi còn thiếu sau lần đối chiếu gần nhất |
| `AskReport.omitted_results` | số | Số kết quả bỏ qua, gồm đoạn, dòng hoặc phản hồi công cụ |
| `AskReport.shortened_lines` | số | Số lượt dòng bị rút ngắn khi hiển thị hoặc đối chiếu |
| `AskReport.model` | `Model` hoặc null | Null khi không cần hỏi model |
| `AskReport.timings` | danh sách `Timings` | Thời gian từng lần gọi model theo thứ tự, gồm thao tác đọc, trả lời và đối chiếu |
| `Statement.text` | chuỗi | Nội dung ý |
| `Statement.citations` | danh sách `Citation` | Ít nhất một trích dẫn |
| `Citation.path` | chuỗi | Đường dẫn tính từ gốc repo |
| `Citation.start_line` | số nguyên | Dòng đầu, đếm từ 1 |
| `Citation.end_line` | số nguyên | Dòng cuối, tính cả dòng này |
| `Citation.quote` | chuỗi | FLOW lấy từ các dòng đã lọc trong đoạn đưa cho model, thay mỗi tab bằng một dấu cách và bỏ ký tự điều khiển hiển thị. Bộ chấm cũng thay mỗi tab bằng một dấu cách |

### Từ FLOW Harness

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `Rule.id` | chuỗi | Mã luật |
| `Rule.severity` | chuỗi | Mức độ; `critical` thì bắt buộc có trong ngữ cảnh |
| `Rule.title` | chuỗi | Tên luật |
| `Rule.gist` | chuỗi | Ý chính, có thể rỗng |
| `Rule.file` | chuỗi | Tệp chứa toàn văn |
| `Memory.name` | chuỗi | Tên ghi nhớ |
| `Memory.description` | chuỗi | Mô tả ngắn, có thể rỗng |
| `Memory.file` | chuỗi | Tệp chứa toàn văn |
| `Plan.slug` | chuỗi | Mã kế hoạch |
| `Plan.status` | chuỗi | Trạng thái do Harness đặt |
| `Plan.next` | chuỗi | Việc kế tiếp, có thể rỗng |
| `Plan.file` | chuỗi | Tệp kế hoạch |
| `Brief.rules` | danh sách `Rule` | Luật khớp với việc đang làm |
| `Brief.memory` | danh sách `Memory` | Ghi nhớ liên quan |
| `Brief.plans` | danh sách `Plan` | Kế hoạch đang mở |

### Máy và số đo

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `Machine.chip` | chuỗi hoặc null | Tên chip; null khi không đọc được |
| `Machine.memory_bytes` | số nguyên hoặc null | RAM, tính bằng byte |
| `Machine.swap_used_mb` | số thực hoặc null | Swap đang dùng, MB |
| `Runtime.name` | chuỗi | Tên chương trình |
| `Runtime.path` | chuỗi hoặc null | Nơi cài; null khi chưa cài |
| `Model.name` | chuỗi | Tên tệp model, không kèm thư mục |
| `Model.runtime` | chuỗi | Phiên bản runtime |
| `Timings.cache_n` | số nguyên | Số token lấy lại từ cache |
| `Timings.prompt_n` | số nguyên | Số token prompt phải xử lý |
| `Timings.prompt_ms` | số thực | Thời gian xử lý prompt, mili giây |
| `Timings.prompt_per_second` | số thực | Token prompt mỗi giây |
| `Timings.predicted_n` | số nguyên | Số token sinh ra |
| `Timings.predicted_ms` | số thực | Thời gian sinh, mili giây |
| `Timings.predicted_per_second` | số thực | Token sinh ra mỗi giây |
| `Report.model` | `Model` | Model được đo |
| `Report.prompt_tokens` | số nguyên | Độ dài prompt yêu cầu |
| `Report.output_tokens` | số nguyên | Số token yêu cầu sinh |
| `Report.runs` | danh sách `Timings` | Các lượt đầu |
| `Report.follow_ups` | danh sách `Timings` | Các lượt sau |
| `Report.median_first_token_ms` | số thực | Trung vị thời gian tới token đầu của lượt đầu |
| `Report.median_follow_up_first_token_ms` | số thực | Như trên, của lượt sau |
| `Report.median_prompt_per_second` | số thực | Trung vị tốc độ xử lý prompt của lượt đầu |
| `Report.median_predicted_per_second` | số thực | Trung vị tốc độ sinh của lượt đầu |
| `Report.before` | `Machine` | Trạng thái máy trước khi đo |
| `Report.after` | `Machine` | Trạng thái máy sau khi đo |
| `run_git` | — | Lệnh git chỉ đọc, tắt hook, pager, fsmonitor, external diff và config toàn cục |

### Bảng tài nguyên

Trả về bảng tài nguyên qua IPC trên macOS, không có ở `--json` của CLI.

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `Resources.interval_seconds` | số nguyên | Khoảng cách giữa hai mẫu, giây |
| `Resources.refresh_seconds` | số nguyên | Nên hỏi lại sau bao nhiêu giây; 1 khi bảng thanh menu đang mở |
| `Resources.span_seconds` | số nguyên | Độ dài khoảng đang xem, giây |
| `Resources.step_seconds` | số nguyên | Mỗi mẫu đại diện cho bao nhiêu giây; lớn hơn `interval_seconds` thì là trung bình |
| `Resources.newest_at` | số nguyên hoặc null | Lúc lấy mẫu mới nhất, mili giây từ 1970 |
| `Resources.facts` | `Facts` | Thông tin máy đổi chậm |
| `Resources.samples` | danh sách `TimedSample` | Lịch sử mẫu của khoảng đang xem, cũ trước mới sau; dài hơn khoảng đó tối đa hai bước |
| `Resources.current` | `TimedSample` hoặc null | Mẫu vừa đo, có thể mới hơn điểm cuối của `samples` |
| `Resources.pressure` | chuỗi hoặc null | Áp lực bộ nhớ; null khi không đọc được |
| `Resources.pressure_percent` | số nguyên hoặc null | 100 trừ phần bộ nhớ macOS báo còn cấp được (`kern.memorystatus_level`) |
| `Resources.core_groups` | danh sách `CoreGroup` | Nhóm nhân của chip; rỗng khi không nhận ra |
| `TimedSample.age_seconds` | số thực | Tuổi của mẫu lúc trả lời, giây |
| `TimedSample.cpu` | `Cpu` hoặc null | Tải CPU; null khi không đọc được |
| `TimedSample.memory` | `MemoryUse` hoặc null | Bộ nhớ; null khi không đọc được |
| `TimedSample.network` | `Rates` hoặc null | Tốc độ mạng; null khi chưa đủ hai lần đọc |
| `TimedSample.gpu` | `Gpu` hoặc null | GPU; đọc xen kẽ với ổ đĩa nên cứ hai mẫu có một null |
| `TimedSample.disk` | `DiskRates` hoặc null | Tốc độ ổ đĩa; đọc xen kẽ với GPU |
| `Gpu.load` | số thực | Phần trăm tải của GPU bận nhất |
| `Gpu.memory` | số nguyên | Bộ nhớ GPU đang dùng, byte |
| `DiskRates.read` | số thực | Byte đọc mỗi giây, cộng mọi ổ |
| `DiskRates.written` | số thực | Byte ghi mỗi giây, cộng mọi ổ |
| `Facts.load` | ba số thực hoặc null | Tải trung bình 1, 5 và 15 phút |
| `Facts.booted_at` | số nguyên hoặc null | Lúc bật máy, giây từ 1970 |
| `Facts.volume` | `Volume` hoặc null | Ổ chứa dữ liệu người dùng |
| `Volume.total` | số nguyên | Dung lượng ổ, byte |
| `Volume.free` | số nguyên | Phần còn trống, byte |
| `Cpu.user` | số thực | Phần trăm cho chương trình, trung bình mọi nhân |
| `Cpu.system` | số thực | Phần trăm cho nhân hệ điều hành |
| `Cpu.cores` | danh sách số thực | Phần trăm tải của từng nhân |
| `CoreGroup.kind` | chuỗi | Loại nhân |
| `CoreGroup.cores` | danh sách số nguyên | Vị trí trong `Cpu.cores` |
| `MemoryUse.total` | số nguyên | RAM của máy, byte |
| `MemoryUse.used` | số nguyên | Tổng ba phần dưới, byte |
| `MemoryUse.app` | số nguyên | Phần của ứng dụng, không tính tệp đệm, byte |
| `MemoryUse.wired` | số nguyên | Phần hệ thống giữ, không nén được, byte |
| `MemoryUse.compressed` | số nguyên | Phần đã nén, byte |
| `MemoryUse.swap` | `SwapUse` hoặc null | Swap; null khi không đọc được |
| `SwapUse.total` | số nguyên | Swap macOS đã cấp, byte |
| `SwapUse.used` | số nguyên | Swap đang dùng, byte |
| `Rates.received` | số thực | Byte nhận mỗi giây |
| `Rates.sent` | số thực | Byte gửi mỗi giây |
| `AppList.apps` | danh sách `AppUsage` | Tối đa 20 ứng dụng dùng nhiều nhất |
| `AppList.total` | số nguyên | Số ứng dụng trước khi cắt danh sách |
| `AppList.unreadable` | số nguyên | Số tiến trình đang chạy mà macOS không cho đọc số byte ổ đĩa; 0 ở các mục khác |
| `AppList.measuring` | đúng hoặc sai | Đúng khi mới có một lần đọc nên chưa tính được tốc độ |
| `AppUsage.name` | chuỗi | Tên ứng dụng |
| `AppUsage.processes` | số nguyên | Số tiến trình được gộp |
| `AppUsage.value` | số thực | Phần trăm CPU, byte RAM, hoặc byte ổ đĩa hay mạng mỗi giây, theo mục đang xem |
| `AppUsage.rates` | `Rates` hoặc null | Hai chiều của mạng hoặc ổ đĩa; với ổ đĩa `received` là đọc, `sent` là ghi; null ở mục CPU và RAM |
| `AppUsage.members` | danh sách `AppProcess` | Tối đa 6 tiến trình dùng nhiều nhất |
| `AppProcess.name` | chuỗi | Tên chương trình |
| `AppProcess.pid` | số nguyên | Mã tiến trình |
| `AppProcess.value` | số thực | Như `AppUsage.value` |
| `Connection.enabled` | đúng hoặc sai | Người dùng đã bật đo kết nối; sai thì các trường đo để trống |
| `Connection.target` | chuỗi | Địa chỉ nhận ping |
| `Connection.checks` | danh sách `Check` | Tối đa 90 lần đo gần nhất, cũ trước mới sau |
| `Connection.latency_ms` | số thực hoặc null | Độ trễ lần đo cuối, mili giây; null khi không có phản hồi hoặc khi `problem` có giá trị |
| `Connection.jitter_ms` | số thực hoặc null | Chênh lệch trung bình giữa hai lần có phản hồi liền nhau |
| `Connection.problem` | chuỗi hoặc null | Nguyên nhân khi không chạy được lệnh đo |
| `Check.age_seconds` | số thực | Tuổi của lần đo, giây |
| `Check.latency_ms` | số thực hoặc null | Độ trễ; null khi không có phản hồi |
| `Device.processor_temperature` | số thực hoặc null | Cảm biến nóng nhất của chip, độ C; chỉ có ở mục CPU |
| `Device.drive` | `Drive` hoặc null | Ổ trong máy; chỉ có ở mục ổ đĩa |
| `Device.link` | `Link` hoặc null | Kết nối mạng mặc định; null ở mục khác hoặc khi máy chưa nối mạng |
| `Drive.name` | chuỗi hoặc null | Tên ổ |
| `Drive.read` | số nguyên hoặc null | Byte đã đọc từ lúc bật máy |
| `Drive.written` | số nguyên hoặc null | Byte đã ghi từ lúc bật máy |
| `Drive.temperature` | số nguyên hoặc null | Độ C, theo SMART |
| `Drive.health` | số nguyên hoặc null | 100 trừ phần trăm độ bền đã dùng theo SMART |
| `Drive.is_verified` | đúng, sai hoặc null | Ổ tự báo đạt SMART; null khi ổ không hỗ trợ |
| `Link.interface` | chuỗi | Tên giao diện, ví dụ `en0` |
| `Link.port` | chuỗi hoặc null | Tên cổng, ví dụ Wi-Fi |
| `Link.is_active` | đúng, sai hoặc null | Giao diện đang nối; null khi macOS không báo |
| `Link.hardware_address` | chuỗi hoặc null | Địa chỉ MAC; null khi macOS che hoặc giao diện không có |
| `Link.is_hardware_address_hidden` | đúng hoặc sai | Đúng khi macOS che địa chỉ MAC với FLOW |
| `Link.factory_address` | chuỗi hoặc null | Địa chỉ MAC gốc của cổng mạng; có thể khác địa chỉ đang dùng vì Wi-Fi dùng địa chỉ riêng |
| `Link.addresses` | danh sách chuỗi | IP nội bộ, bỏ địa chỉ tạm và địa chỉ liên kết |
| `Link.received` | số nguyên hoặc null | Byte nhận từ lúc bật máy |
| `Link.sent` | số nguyên hoặc null | Byte gửi từ lúc bật máy |

### Terminal trong Desk

`paste_terminal` nhận `id` và `input` như `write_terminal`, trả boolean. Chỉ trả true khi có toàn văn kèm tín hiệu đầu vào của cầu nối. False nghĩa là chỉ thấy dấu hiệu dán, người dùng tự kiểm tra và nhấn Enter. Không thấy dấu hiệu nào thì báo lỗi.

`list_terminals` trả danh sách `RunningShell`: shell đang chạy ở thư mục đang mở.

Kênh của mỗi terminal chở đầu ra dạng byte và ba loại tin, phân biệt bằng trường `kind`:

| Tin | Kèm theo |
|---|---|
| `foreground` | `process`: tên tiến trình đang chạy ở tiền cảnh, không kèm đường dẫn hay tham số; gửi khi tên đổi |
| `discarded` | `bytes`: tổng số byte đầu ra đã bỏ |
| `exited` | `code`: mã thoát, null khi không rõ; `signal`: tín hiệu đã dừng shell, null khi không có |

### Giá trị cố định

| Nhóm | Giá trị |
|---|---|
| Kiểu diff | `since_start`, `against_base`, `uncommitted` |
| Lý do bỏ qua | `secret_path`, `hidden`, `build_directory`, `lock_or_minified`, `too_large`, `not_text`, `unreadable` |
| Mã cảnh báo | `files_skipped`, `lines_redacted`, `results_capped`, `context_omitted`, `no_code_found`, `no_search_terms`, `harness_failed`, `statements_unverified`, `reasoning_missing`, `citations_rejected` |
| Trạng thái câu trả lời | `answered`, `insufficient` |
| Trạng thái máy chủ model | `ready`, `loading`, `unreachable`, `failed` |
| Áp lực bộ nhớ | `normal`, `warning`, `critical` |
| Loại nhân | `efficiency`, `performance`, `super` |
| Chỉ số tài nguyên | `cpu`, `memory`, `network` |
| Khoảng xem tài nguyên | `two_minutes`, `quarter_hour`, `hour`, `day` |
| Trạng thái Harness | `missing`, `not_initialised`, `unsupported`, `failed`, `ready` |
| Trạng thái server MCP | `ready`, `needs_sign_in`, `command_missing`, `unreachable`, `failed` |
| Lý do agent không nhận server MCP | `no_server_flag`, `event_stream` |
| Lý do server MCP không đọc được | `not_json`, `not_a_block`, `empty_block`, `not_an_object`, `needs_connection`, `invalid_url`, `arguments_not_text`, `environment_not_text`, `headers_not_text`, `invalid_variable_name`, `invalid_header_name`, `control_character`, `unknown_transport`, `unclosed_quote`, `trailing_backslash`, `curly_quote`, `long_dash`, `missing_command`, `agent_command`, `unreadable` |

**Bộ đo tài nguyên** là phần của Desk hiển thị CPU, RAM, SSD và lưu lượng mạng trên thanh menu macOS. Tốc độ mạng tính theo byte mỗi giây trên các giao diện có tên bắt đầu bằng `en`. **Bảng tài nguyên** mở ra từ thanh menu, mỗi lần hiện một trong bốn chỉ số CPU, RAM, SSD, Mạng, dùng chung lịch sử mẫu của bộ đo. **Dải đo** là cụm CPU, RAM, Swap, GPU, Ổ đĩa, Mạng ở thanh trạng thái của Desk. **Thẻ chỉ số** mở ra khi bấm một mục trong dải đo và chỉ nói về mục đó. **Áp lực bộ nhớ** là mức macOS tự báo: `normal`, `warning`, `critical`. **Ứng dụng** trong bảng là các tiến trình cùng một gói `.app` ngoài cùng; tiến trình của FLOW và `llama-server` do FLOW mở gộp thành FLOW.

## Quyền công cụ MCP

| Trường | Kiểu | Ý nghĩa |
|---|---|---|
| `Grant.desk_worktrees` | boolean | Cho phép mục FLOW của Desk dùng quyền repo gốc với worktree hợp lệ. Chỉ ghi khi true. Thiếu trường tương đương false. Chỉ bật bằng `--desk-worktrees` khi xác nhận mức standard hoặc extended |
| `Grant.root` | đường dẫn | Thư mục repo đã chuẩn hóa khi người dùng xác nhận |
| `Grant.local_key` | chuỗi hoặc null | Khoá ngẫu nhiên mới mỗi lần cấp quyền local, chỉ đặt riêng cho client chạy tại máy |
| `Grant.level` | chuỗi | `local`, `standard` hoặc `extended`. Thu hồi xoá tệp quyền |
| `Grant.harness` | đường dẫn hoặc null | Chương trình lấy luật bên ngoài repo đã được người dùng chọn |

## Bản bàn giao Handoff v1

`list_handoffs` nhận mã `worktree` của Desk và trả danh sách cặp mã nhiệm vụ, trạng thái. `read_handoff` nhận cùng mã cây và mã `task`, trả `HandoffRead`. Chỉ đọc từ kho của repo gốc.

| Trường | Kiểu | Ý nghĩa |
|---|---|---|
| `HandoffRead.document` | `Handoff` | Bản v1 đã qua kiểm tra |
| `HandoffRead.target` | đường dẫn hoặc null | Worktree duy nhất của repo có nhánh đã lưu và còn trong phạm vi Desk. Null thì chặn gửi |

`HandoffStore` quản lý bản mới nhất theo thư mục repo và mã nhiệm vụ.

`Handoff` mô tả một nhiệm vụ giữa các phiên. `version` là 1. `task` mang mã `id`, mục tiêu `goal` và trạng thái `status`. `source` nêu agent, dự án, nhãn worktree, nhánh, commit và trạng thái qua `agent`, `project`, `worktree`, `branch`, `commit`, `state`.

`decisions` và `constraints` là quyết định và ràng buộc. `completed`, `in_progress`, `pending` phân biệt việc đã xong, phần đang dở và việc chưa bắt đầu. `files` là tên tệp tương đối. `attempts` ghi cách đã thử. Mỗi mục `verification` có phép kiểm `check`, kết quả `result` và tham chiếu `reference`. `unknowns` là thông tin chưa rõ, `omissions` là phần lược bỏ, `next` gợi ý bước tiếp.

## Vòng đời phiên agent

`agents::supervisor::lifecycle` xác định trạng thái phiên từ tiến trình và hook. Một lượt hoàn tất vẫn có thể nhận lượt tiếp theo.

## Bằng chứng chỉnh sửa theo phiên

- **Thao tác sửa** (`Operation`) gồm mã phiên, lượt và thao tác do bộ điều phối ánh xạ. Mã công cụ có thể trùng giữa hai phiên.
- **Đích** (`Target`) gồm mã duy nhất cho một vòng đời worktree trong bộ nhớ và đường dẫn tương đối. Cây tạo lại phải cấp mã khác.
- **Phiên bản** (`revision`) là số thứ tự tăng từng đơn vị theo đích, bắt đầu từ 1. Khoảng dòng trong `Edit` tính từ 0, không gồm điểm kết thúc. Truy vấn người sửa dùng số dòng tính từ 1.
- **Luồng thay đổi trực tiếp** (`LiveImpact`) ghép phiên Desk với hội thoại của agent và các đích được phép theo dõi. Hai phiên cùng theo dõi một đích dùng chung mốc nội dung đã xác minh gần nhất.
- **Phiên Codex qua stdio** (`codex_stdio`) là tùy chọn cho một lần gọi `create_agent_session`. Mặc định là `false`. Khi bật, Desk chạy Codex App Server qua hai đường ống riêng. Terminal hiển thị hội thoại và nhận lệnh cục bộ.
- **Nhật ký chung theo thư mục** (`SessionImpactRegistry`) giữ chuỗi phiên bản trong RAM của tiến trình giữ phiên cho các phiên stdio đang mở cùng thư mục. Mỗi phiên có danh sách tệp đăng ký và kết quả xem lại riêng. Trường `lines` là số dòng hiện còn hiệu lực, `history` là các dòng thêm và bỏ của chính phiên đó.

### Thay đổi theo phiên

`codex_stdio` trên phiên cho biết Desk có dùng cầu nối Codex App Server. Lệnh `read_session_diff` nhận `id` phiên và `worktree` đã chọn. Trong `files`, mỗi `path` có `added` và `removed` là các cặp số dòng và nội dung. Khi `problem` có giá trị, Desk không trả nội dung tệp đó. `omitted` đếm số tệp vượt giới hạn của lượt đọc.

Trường `repository_root` trên mỗi cây là đường dẫn cây chính của kho, dùng phân biệt hai kho trùng tên khi chọn phiên xem cùng.

| Trường | Kiểu | Ý nghĩa |
|---|---|---|
| `WorktreeChoice.repository_root` | chuỗi | Đường dẫn cây chính hoặc thư mục thường |
| `AgentSessionInfo.codex_stdio` | boolean | Phiên dùng Codex App Server qua stdio |
| `AgentSessionInfo.session_diff` | boolean | Phiên hỗ trợ xem thay đổi theo tác giả qua Codex App Server hoặc kênh hook Claude. Vẫn đúng sau khi tiến trình thoát, tới khi đóng phiên hoặc tắt hook |
| `SessionDiff.files` | danh sách `FileDiff` | Tệp có thao tác trong nhật ký của phiên hoặc đích chuyển đã xác minh còn dòng của phiên |
| `SessionDiff.omitted` | số nguyên | Số tệp chưa trả vì vượt giới hạn |
| `SessionDiff.missed` | danh sách `MissedEdit` | Tối đa 16 lần sửa đã chạy nhưng không ghi nhận được |
| `SessionDiff.elsewhere` | danh sách `BranchDiff` | Các nhánh khác phiên đã sửa trong cùng cây, nhánh rời gần nhất đứng trước |
| `SessionDiff.branches_omitted` | số nguyên | Số nhánh cũ của cây đã bỏ khỏi bộ nhớ vì vượt 16 nhánh |
| `BranchDiff.branch` | chuỗi | Tên nhánh không được checkout ở cây này |
| `BranchDiff.deleted` | boolean | Nhánh không còn trong repo, khi đó `files` trống |
| `BranchDiff.files` | danh sách `FileDiff` | Dòng của phiên còn trong commit mới nhất của nhánh |
| `MissedEdit.path` | chuỗi | Đường dẫn trong cây, hoặc chỉ tên tệp khi nằm ngoài cây |
| `MissedEdit.reason` | chuỗi | Mã lý do, giao diện đổi thành câu giải thích |
| `SessionDiff.missed_total` | số nguyên | Tổng số lần sửa không ghi nhận được |
| `FileDiff.path` | chuỗi | Đường dẫn tương đối trong cây của phiên |
| `FileDiff.status` | chuỗi hoặc null | Loại thay đổi theo phiên, `added`, `modified`, `deleted` hoặc `renamed`. Khi không xác minh được thì trả null |
| `FileDiff.removed` | danh sách cặp | Số dòng từ 1 và nội dung bị xóa trên bản mốc |
| `FileDiff.added` | danh sách cặp | Số dòng từ 1 và nội dung được thêm còn trên đĩa |
| `FileDiff.added_total` | số nguyên | Số dòng phiên đã thêm, vẫn đúng khi nội dung bị bỏ vì `problem` là `Limit` |
| `FileDiff.removed_total` | số nguyên | Số dòng phiên đã bỏ, vẫn đúng khi nội dung bị bỏ vì `problem` là `Limit` |
| `FileDiff.outside` | số nguyên | Số dòng thêm hoặc bỏ sau mốc đầu mà không qua công cụ sửa của phiên nào |
| `FileDiff.others` | danh sách số nguyên | Các phiên khác còn mở đã sửa cùng tệp |
| `FileDiff.problem` | chuỗi hoặc null | Lý do không thể hiển thị dòng, null khi đã xác minh |

### Sự kiện sửa tệp trong bộ nhớ

`ToolEdit` gắn một thao tác với hội thoại, lượt, mã gọi công cụ, giai đoạn, thư mục gốc và đường dẫn tuyệt đối. `TextChange` biểu diễn thay chuỗi (`Replace`) hoặc ghi toàn bộ nội dung (`Write`).

`EditEvent` biểu diễn lúc bắt đầu hoặc kết thúc một lượt hoặc một thao tác sửa. `FilePatch` mang đường dẫn và phần thay đổi của tệp. `EditReceipt` đối chiếu mã luồng, lượt, thao tác và thư mục đã đăng ký. `CodexReceipt` là tên tương thích cho mã gọi cũ. Những kiểu này không bổ sung trường JSON công khai.

Trong giao thức nội bộ của cầu nối stdio, `Track.text` và `Review.text` là nội dung tệp hoặc null nếu đường dẫn đã kiểm tra không tồn tại. `Event.after` ánh xạ mỗi đường dẫn tới cùng kiểu giá trị. Thiếu khóa là thiếu bằng chứng. Chuỗi rỗng chỉ tệp trống. `Follow.path` là đích tương đối trong cây của phiên. `Follow.editing` bằng false khi kiểm tra để xem, bằng true khi cần theo dõi lượt sửa tiếp theo.
