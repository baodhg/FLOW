# Kiến trúc

Tệp này mô tả FLOW hiện gồm những phần nào và các phần ghép với nhau ra sao. Trạng thái nào do module nào giữ nằm ở [Trạng thái](state.md), số đo và các lần thử với agent thật nằm ở [Số đo](measurements.md).

## Các tầng

```
4 Giao diện   handoff_cli · main · commands · mcp_worktree · mcp_access · mcp_protocol · mcp_tools
3 Đầu ra      output
2 Khả năng    handoff_store · handoff · ask · retrieval · rewrite · exact_search · search · declarations · vietnamese · definitions · context · bench · page
              context_source
              commit_draft · past_sessions · agent_usage · running_model
1 Nguồn       git · git_index · git_write · git_ignore · git_conflicts · git_branches · git_history · landed_commits · check_log · pull_requests · exposed_secrets · changed_paths · branch_trail
              workspace · harness · runtime · machine · monitor · app_usage · device · connection · transcripts · agent_protocol
0 Nền         error · process · text
```

Một module chỉ được dùng tầng thấp hơn hoặc cùng tầng, và không được tạo vòng. Sơ đồ và bảng dưới phải khớp với nhau và với mã; `tests/docs.rs` kiểm các điều này.

| Module | Tầng | Việc | Dùng |
|---|---|---|---|
| `handoff_cli` | 4 giao diện | Xem, xác nhận và xuất bản bàn giao | `handoff`, `handoff_store` |
| `main` | 4 giao diện | Đọc tham số, in kết quả, chọn mã thoát | `error`, `mcp_access`, `mcp_protocol`, `output` |
| `mcp_protocol` | 4 giao diện | Bắt tay và đọc từng dòng JSON-RPC qua stdio | không |
| `mcp_tools` | 4 giao diện | Đăng ký công cụ, kiểm quyền và lọc kết quả trước khi trả | `context`, `context_source`, `error`, `harness`, `output`, `search`, `workspace` |
| `mcp_access` | 4 giao diện | Cấp và kiểm tra quyền MCP theo thư mục của người dùng | `mcp_worktree` |
| `mcp_worktree` | 4 giao diện | Kiểm tra liên kết Git hai chiều và danh tính thư mục của phiên | không |
| `commands` | 4 giao diện | Mỗi lệnh gọi lõi và soạn kết quả | `ask`, `bench`, `context`, `error`, `exact_search`, `git`, `harness`, `machine`, `output`, `page`, `rewrite`, `runtime`, `search`, `workspace` |
| `output` | 3 đầu ra | Lớp bọc JSON, metadata, cảnh báo, schema | `ask`, `bench`, `branch_trail`, `context`, `error`, `exact_search`, `git`, `harness`, `machine`, `page`, `runtime`, `search`, `workspace` |
| `handoff_store` | 2 khả năng | Kho bản bàn giao riêng theo repo và nhiệm vụ | `handoff` |
| `handoff` | 2 khả năng | Kiểm dữ liệu bàn giao giữa các agent | `workspace` |
| `ask` | 2 khả năng | Hỏi model và kiểm từng trích dẫn | `context`, `error`, `harness`, `retrieval`, `runtime`, `search`, `workspace` |
| `bench` | 2 khả năng | Đo tốc độ với prompt lấy từ mã thật | `error`, `machine`, `runtime`, `workspace` |
| `context` | 2 khả năng | Ghép luật và mã trong ngân sách token | `error`, `harness`, `search`, `text` |
| `context_source` | 2 khả năng | Cây, nhánh, commit, tệp chưa commit và dấu nội dung của từng đoạn đưa cho agent; chỉ MCP dùng | `context`, `process`, `search`, `workspace` |
| `definitions` | 2 khả năng | Kèm dòng định nghĩa của hằng số được nhắc trong đoạn tìm thấy | `search`, `workspace` |
| `retrieval` | 2 khả năng | Bốn thao tác chỉ đọc và tập dòng đã hiện | `definitions`, `search`, `workspace` |
| `rewrite` | 2 khả năng | Yêu cầu model đề xuất từ khoá tiếng Anh và kiểm danh sách trả về | `error`, `runtime` |
| `commit_draft` | 2 khả năng | Soạn nội dung commit từ phần đã stage bằng model tại máy, theo văn phong commit gần đây; chỉ Desk dùng | `error`, `git`, `git_write`, `runtime` |
| `declarations` | 2 khả năng | Chia tệp mã thành vùng theo khai báo, kèm tên | `workspace` |
| `search` | 2 khả năng | Cắt đoạn theo khai báo, xếp hạng BM25 | `declarations`, `error`, `page`, `text`, `vietnamese`, `workspace` |
| `vietnamese` | 2 khả năng | Mở rộng truy vấn theo từ điển Việt–Anh | `text` |
| `exact_search` | 2 khả năng | Tìm từng chỗ khớp theo dòng và cột ký tự | `error`, `page`, `workspace` |
| `page` | 2 khả năng | Con trỏ phân trang | `error`, `workspace` |
| `agent_usage` | 2 khả năng | Tổng hợp bộ đếm và hạn mức theo nguồn đã bật | `past_sessions`, `transcripts` |
| `running_model` | 2 khả năng | Model và effort mới nhất từ bản ghi của CLI đang chạy; chỉ Desk dùng | `transcripts` |
| `past_sessions` | 2 khả năng | Phiên agent cũ trong bộ nhớ: lọc theo thư mục, tìm không dấu, phân trang; chỉ Desk dùng | `error`, `text`, `transcripts` |
| `git` | 1 nguồn | Liệt kê, đọc diff và tạo/xoá worktree qua lệnh Git đã cách ly | `error`, `process`, `workspace` |
| `git_index` | 1 nguồn | Bản sao riêng của index cho một lượt stage hoặc commit, ghép vào index thật dưới khoá của Git; chỉ Desk dùng | `error`, `git`, `process` |
| `git_write` | 1 nguồn | Đọc phần đã stage và chưa stage, stage theo dòng, bỏ thay đổi, hoàn tác và commit; chỉ Desk dùng | `error`, `exposed_secrets`, `git`, `git_index`, `process` |
| `git_ignore` | 1 nguồn | Thêm tệp vào `.gitignore` và bỏ track khi người dùng bấm; chỉ Desk dùng | `error`, `git`, `git_write` |
| `exposed_secrets` | 1 nguồn | Tìm tệp giống secret chưa bị ignore, gồm tệp vừa add hoặc commit trên nhánh; chỉ Desk dùng | `error`, `git`, `process`, `workspace` |
| `git_conflicts` | 1 nguồn | Đọc khối xung đột và hai bên của merge, rebase; ghi kết quả đã chọn và mở lại xung đột; chỉ Desk dùng | `error`, `git`, `git_history`, `git_write`, `workspace` |
| `git_branches` | 1 nguồn | Liệt kê nhánh, stash, remote; đổi nhánh, merge, rebase, cherry-pick, revert, stash, fetch, pull, push; chỉ Desk dùng | `error`, `git`, `git_history`, `git_write` |
| `check_log` | 1 nguồn | Dựng log của job CI thành từng dòng: bỏ mã điều khiển, che bí mật, đếm phần không hiện | `workspace` |
| `pull_requests` | 1 nguồn | Đọc, tạo và merge PR trên GitHub qua `gh` của người dùng; chỉ tự chạy phần đọc của nhánh đang xem theo ADR-0027, chỉ Desk dùng | `check_log`, `error`, `git`, `git_branches`, `git_write`, `process` |
| `landed_commits` | 1 nguồn | Tìm commit squash hoặc cherry-pick mang đúng bản vá của một nhánh, kèm dòng nó thêm và bỏ; chỉ đọc, chỉ Desk dùng | `error`, `git` |
| `git_history` | 1 nguồn | Đọc lịch sử commit của cây hoặc một tệp và diff từng commit, blame, đọc một bản của tệp ở đĩa, index, nhánh hoặc commit; chỉ đọc, chỉ Desk dùng | `error`, `git`, `process`, `workspace` |
| `changed_paths` | 1 nguồn | Liệt kê tên tệp đã đổi kèm giờ sửa, từ `git status` và từ khoảng commit | `error`, `git`, `process` |
| `branch_trail` | 1 nguồn | Chụp điểm xuất phát, theo dõi reflog và trạng thái nhánh, tạo diff có nhãn | `changed_paths`, `error`, `git`, `git_branches`, `process` |
| `harness` | 1 nguồn | Luật, plan, ghi nhớ từ FLOW Harness (tuỳ chọn) | `process`, `workspace` |
| `app_usage` | 1 nguồn | CPU, RAM, ổ đĩa, mạng gộp theo ứng dụng trên macOS | `monitor`, `process` |
| `connection` | 1 nguồn | Đo internet khi người dùng bật, theo ADR-0032 | `process` |
| `device` | 1 nguồn | Nhiệt độ, ổ trong máy và kết nối mạng trên macOS | `app_usage`, `process` |
| `monitor` | 1 nguồn | Bộ đếm tài nguyên động của macOS | `machine`, `process` |
| `machine` | 1 nguồn | Chip, RAM, swap, runtime đã cài | `process` |
| `runtime` | 1 nguồn | Gọi llama-server trên loopback và kiểm trần 256 token suy nghĩ mỗi lượt đọc và trả lời | `error`, `workspace` |
| `workspace` | 1 nguồn | Đọc tệp, bỏ tệp bí mật, che dòng bí mật | `error` |
| `agent_protocol` | 1 nguồn | Trạng thái hoạt động và ghép lượt hội thoại trong bộ nhớ, che bí mật | `workspace` |
| `transcripts` | 1 nguồn | Tìm và giải mã bản ghi phiên thành sự kiện nội bộ | `agent_protocol` |
| `error` | 0 nền | Mã lỗi và gợi ý dùng chung | không |
| `process` | 0 nền | Chạy chương trình khác có giới hạn thời gian và đầu ra | không |
| `text` | 0 nền | Tách từ, bỏ dấu, ước lượng token | không |

Lõi và CLI là một crate, một binary. Tầng giao diện chịu trách nhiệm in kết quả. `main` xử lý đầu ra chung, `handoff_cli` quản lý bản xem trước, xác nhận trên terminal và xuất v1 qua stdout. `handoff` kiểm dữ liệu và `handoff_store` quản lý kho riêng theo [ADR-0019](../decisions/ADR-0019-handoff-checkpoints.md). Mỗi loại dữ liệu ngoài có đúng một cửa vào ở tầng nguồn: tệp qua `workspace`, model qua `runtime`, Harness qua `harness`, cấu hình phần cứng qua `machine`, bộ đếm động qua `monitor`, mức dùng theo ứng dụng qua `app_usage`.

## Các tầng của Desk

```
5 Giao diện   commands · companion · git_actions · handoffs · window · menu_bar · monitor · panel
4 Điều phối   agent_runtime · ask · updates
3 Phiên       agents · branches · inbox · places
2 Agent       agent_launch · agent_hooks · agent_sandbox · agent_mcp_config · closed_paths · codex_stdio · mcp_delivery · mcp_servers · session_host · session_impact
1 Khả năng    agent_version · file_changes · folder_changes · impact · impact_patch · live_impact · language · mcp_check · mcp_connection · mcp_paste · model_catalog · search_path · settings
              terminals · worktree_command · worktree_setup
0 Nền         answer · command_words · edit_event · folder · git_turns · paste_echo · private_file · probe · review · terminal_config
```

Mỗi tên là một module trong `desk/src`, gồm cả thư mục con cùng tên. Module chỉ dùng tầng thấp hơn hoặc cùng tầng, và không được tạo vòng. `tests/docs.rs` đối chiếu sơ đồ này với mã, trừ mã test. `lib.rs` và `main.rs` ghép các module nên không thuộc tầng nào.

Khi hai module cần gọi lẫn nhau, đưa kiểu dùng chung xuống tầng thấp hơn, hoặc để nơi ghép truyền hàm vào như `lib.rs` truyền `panel::toggle` cho `monitor::start`.

## Trạng thái

Mỗi trạng thái dùng chung có một module giữ, module khác chỉ đọc hoặc đổi qua hàm của module đó. [Bảng trạng thái](state.md) ghi từng tệp giữ gì và khi nào mất. Module mới giữ trạng thái sau khoá, biến nguyên tử hoặc ô khởi tạo một lần thì thêm dòng vào bảng; `tests/docs.rs` báo khi thiếu.

## Phụ thuộc trực tiếp giữa các crate

| Crate | Trách nhiệm | Phụ thuộc trong workspace |
|---|---|---|
| `flow-local` | Đọc mã, Git, truy xuất, kiểm quyền MCP, CLI | Không có |
| `flow-terminal` | PTY, nhóm tiến trình và trình canh | Không có |
| `flow-desk` | IPC Tauri và điều phối vòng đời phiên | `flow-local`, `flow-terminal`, `flow-quit` trên macOS |
| `flow-quit` | Xử lý yêu cầu thoát của macOS | Không có |
| `flow-web` | Đưa trang của Desk ra trình duyệt khi phát triển, không nằm trong app phát hành | `flow-desk` |

Bài kiểm tra trong `tests/docs.rs` đọc tên gói qua Cargo để nhận ra cả phụ thuộc đổi bí danh. Lõi và Terminal không phụ thuộc trực tiếp vào nhau, Desk hay Tauri.

## Desk

Theo [ADR-0014](../decisions/ADR-0014-tauri-desk-workspace.md), `desk/` là crate riêng `flow-desk` trong cùng Cargo workspace, gọi thẳng thư viện `flow_local`. Lõi không biết tới Desk hay Tauri.

```
ui/  giao diện React ──IPC──▶ desk/  vỏ Tauri ──▶ src/  lõi
```

- Trang gọi các lệnh IPC có kiểu cho thư mục, tìm kiếm, tệp, Git, PR, terminal, agent, hộp tin, cập nhật, server MCP, worktree và bố cục. Lệnh được đăng ký trong `desk/src/lib.rs`, khai báo trong `desk/build.rs` và cấp cho từng cửa sổ trong `desk/capabilities/`; thiếu một chỗ thì trang không gọi được, và `desk/tests/config.rs` so cả ba. Tạo agent chỉ nhận mã worktree, tên agent, nơi chạy và lựa chọn setup; chương trình, tham số và môi trường lấy từ cài đặt người dùng. `save_agent_launch` đổi các mục này, và chỉ ghi sau khi người dùng bấm Lưu ở hộp xác nhận của hệ điều hành.
- `agents::supervisor::lifecycle` ghép trạng thái tiến trình và hoạt động từ hook. Desk chỉ giữ sự kiện cho mã phiên đã đăng ký trước khi mở PTY. Desk xóa mã khi mở trực tiếp thất bại hoặc khi quên phiên. Phiên đã tạo để chạy setup vẫn giữ mã cho đến khi quên phiên, kể cả khi mở PTY sau setup thất bại. Desk đếm và bỏ qua sự kiện có mã ngoài danh sách này. Mỗi lần đọc chỉ giữ cập nhật hợp lệ mới nhất cho từng phiên và áp dụng sau khi đọc thành công. Hook chỉ quyết định hoạt động khi tiến trình đang sống và chưa nhận yêu cầu dừng. Hoàn tất một lượt vẫn giữ phiên để nhận lượt mới. Khi chưa có hook, Desk ước lượng theo đầu ra của PTY và ghi nguồn là `guess`: im lặng 8 giây thì là đang chờ; sau đó đầu ra phải kéo dài ít nhất 1 giây mới là đang chạy, vì CLI đang rảnh [vẫn vẽ lại màn hình](measurements.md#ngủ-qua-đêm-2026-12-31).
- Desk tính `health` mỗi khi đọc phiên, dùng cùng một lần khóa bộ đệm để lấy thời gian im lặng và dấu đóng luồng. Luồng đọc kết thúc do EOF hoặc lỗi đọc có ưu tiên cao nhất (`output_closed`). Dấu này không xác nhận mất mạng. Hook chờ và hoàn tất giữ nguyên ý nghĩa dù PTY im lâu. Nếu không có hook, từ 8 giây im lặng Desk báo `quiet`. Với hook làm việc đã ít nhất 120 giây và có số đo PTY, Desk báo `long_running`. Khi cả tuổi hook lẫn thời gian im lặng của PTY đạt ngưỡng nghi treo, Desk báo `stall_suspected`. Tín hiệu mới được xét ngay lần đọc kế tiếp. Không dùng kết quả này để đổi trạng thái vòng đời, phát thông báo, dừng hoặc khởi động lại phiên.
- Trên macOS, `health.runtime` kết hợp mẫu tài nguyên mới nhất của đúng phiên với trạng thái hook và PTY đã tính trong lần đọc. Chỉ dùng mẫu đầy đủ, có tiến trình và không quá 6 giây. Khi hook hoặc đầu ra mới dưới 8 giây, CPU cao kéo dài cho tín hiệu `computing`. Sau mốc này, CPU cao nhưng thiếu dấu hoạt động mới cho tín hiệu `busy_without_progress`. Hai tín hiệu chỉ là ước lượng. Dữ liệu ra có thể lặp và CPU có thể do tiến trình con dùng. Chờ người dùng, hoàn tất lượt, nghi treo, luồng đóng và trạng thái chưa rõ giữ ưu tiên. Cờ bộ nhớ độc lập. Chẩn đoán không đổi trạng thái phiên hay gợi ý khôi phục và không đọc thêm tiến trình khi liệt kê phiên.
- Desk lấy mẫu từ hai hook hợp lệ `working` rồi `done` cùng phiên, kể cả khi đọc chung một đợt. Giữa hai mốc, `PreToolUse` và `PostToolUse` được chuẩn hóa thành `tool_progress`. Tín hiệu này làm mới tuổi hook nhưng giữ mốc bắt đầu lượt. Desk đếm và bỏ qua tín hiệu công cụ ngoài lượt đang làm việc. Không lưu đầu vào hay đầu ra công cụ trong sự kiện tiến độ. Người dùng cài lại hook để bổ sung hai mục mới khi trạng thái cấu hình báo thiếu. Bỏ qua khoảng không dương, hai mã CLI khác nhau và lượt có hook chờ quyền xen giữa. Mẫu phản ánh thời gian hoàn tất lượt theo hook, có thể gồm thời gian chạy công cụ. Chỉ cập nhật lịch sử khi đọc thành công. Desk giữ trong RAM 16 mẫu gần nhất cho từng cấu hình, tối đa 64 cấu hình có mẫu mới nhất. Khóa gồm tên agent, nhà cung cấp, đường dẫn CLI, model, effort và tốc độ khi mở phiên. Các phiên dùng mặc định cùng chia sẻ nhóm mặc định, Desk không biết model thực nếu CLI tự đổi trong phiên.
- Dưới 5 mẫu, ngưỡng nghi treo là 120 giây. Từ 5 mẫu, dùng gấp đôi trung vị tính theo mili giây, làm tròn lên giây và giới hạn từ 120 đến 600 giây. Đây là quy tắc thử nghiệm, chưa hiệu chỉnh bằng tải thực. Mỗi phiên lưu kết quả tra ngưỡng gắn với bản lịch sử đã đọc. Khi lịch sử đổi, phiên tra lại ở lần đọc kế tiếp. Desk tính lại khi nhận mẫu, dùng chung giữa các phiên cùng cấu hình trong một supervisor và xóa lịch sử khi supervisor kết thúc.
- Desk dùng cùng bộ quy tắc để trả `AgentInfo.capabilities` và kiểm tra mức suy luận, tốc độ trước khi chạy. Adapter được nhận diện theo tên chương trình. Desk dùng model sau khi xét tham số nhập tay và chỉ lấy năng lực riêng từ danh mục còn hiệu lực. Claude kiểm cờ Fast, Codex kiểm hạng dịch vụ priority. Việc liệt kê không tự dò lại. Chính sách thử lại khi dò model độc lập với khả năng tiếp tục phiên.
- Khi lệnh mở hoặc tiếp tục phiên trả lỗi, Desk giữ `error` và `meta`, thêm `recovery`. Chỉ mã `model_loading` và `model_unreachable` được đề xuất thử lại thủ công tối đa ba lần, lần lượt chờ 5, 15 và 45 giây sau lần thất bại trước. Với mã khác, kiểm tra lỗi mở trước khi quyết định. Bảng tạo phiên và tab lịch sử lấy thời gian chờ đầu tiên còn lại từ máy chủ. Hết giờ chỉ bật nút thử lại. Nếu phải xác nhận, Desk nêu thao tác sẽ làm trước khi gửi yêu cầu. Đổi model mở cài đặt agent. Khi thiếu chỉ dẫn, giữ nguyên nguyên nhân lỗi.
- Mỗi cấu hình agent có tên riêng. Với Claude và Codex, `AgentProfile` lấy nhà cung cấp và thư mục cấu hình đã lưu cho CLI. Khi bấm Làm mới, Desk dùng cùng thư mục như lúc mở hoặc tiếp tục phiên. Đổi chương trình, nhà cung cấp hoặc thư mục sẽ ẩn danh mục cũ. Lượt dò mới theo hồ sơ khác không chờ lượt cũ và kết quả trả về muộn không thể ghi đè lượt mới. Thư mục là dấu hiệu nhận diện cấu hình. Nếu đăng nhập lại ngay trong cùng thư mục, cần làm mới danh mục.
- Trạng thái đăng nhập theo hồ sơ và sự có mặt của model trong danh mục là hai bằng chứng riêng. Chúng không xác nhận một yêu cầu suy luận sẽ được chấp nhận. Không ghép hạn mức của nhật ký mặc định với tài khoản của một hồ sơ riêng. Ảnh Codex chia theo phạm vi, gói và cửa sổ. Hai tài khoản cùng gói và phạm vi trong một nguồn có thể dùng chung ảnh mới nhất. Chỉ tính phần còn lại trong 10 phút từ lúc chụp và trước giờ đặt lại. Ảnh tương lai hoặc phạm vi không nhận diện được tính vào dòng không đọc được.
- Trong cùng một AgentRegistry, tải danh mục và tìm model mặc định khi mở hoặc tiếp tục phiên dùng chung một lượt đọc `v1/models` cho mỗi địa chỉ loopback đang được hỏi. Desk tính thời gian chờ từ lúc nhận lỗi tạm thời. Yêu cầu sớm trả lỗi kèm số giây còn lại, không gọi máy chủ và không tiêu thêm lượt. Nếu cả ba lần thử lại đều lỗi tạm thời, Desk chờ 5 phút trước khi cho thử một lượt theo yêu cầu. Nếu lỗi tạm thời tiếp diễn, mỗi lượt tiếp theo vẫn phải cách 5 phút. Thành công hoặc lỗi khác kết thúc chuỗi. Desk không tự gọi lại.
- Trạng thái chỉ giữ trong bộ nhớ, tối đa 64 địa chỉ. Khi đầy, Desk thay một mục đã hết thời gian chờ và không có lượt đang chạy, hoặc báo lỗi nếu mọi mục đều bận. Giới hạn này chỉ áp dụng cho bước dò model của agent. Chọn sẵn model bỏ qua bước dò khi mở phiên. CLI Claude và Codex có đường đọc danh mục riêng.
- Với phiên đã có trong danh sách, Desk đề nghị kiểm tra khi nghi treo hoặc luồng đầu ra đóng, xem lỗi nếu phiên thất bại. Khi tín hiệu trở lại, khuyến nghị được tính lại. Các phiên này không có lịch thử lại. Không suy đoán từ văn bản do CLI in ra, không tự gửi lại nội dung hoặc khởi động lại tiến trình.
- Khi đọc tiếp JSONL, Desk đối chiếu tối đa 128 byte ngay trước vị trí đã đọc nếu tệp thay đổi. Nếu đoạn đó khác hoặc tệp ngắn đi, Desk đọc lại từ đầu. Dòng dở chờ lần đọc sau. Dòng quá 16 KiB được đếm khi gặp dấu xuống dòng. Cơ chế này không phân biệt được mọi lần ghi đè có cùng đoạn đối chiếu.
- Lệnh setup và archive của worktree chạy trong PTY riêng do `worktree_command` mở, có mã terminal riêng. Khi `startup` là `wait`, lõi giữ sẵn mã phiên rồi mới mở agent bằng mã đó sau khi setup thoát với mã 0; `create_agent_session` trả lời ngay, không chờ. `attach_agent` mở được cả terminal của agent lẫn của hai lệnh này. `remove_agent_worktree` chờ archive ở luồng nền riêng.
- `AgentRuntime` điều phối worktree và lệnh setup. `agents::supervisor` giữ các phiên, nối PTY, đọc trạng thái hook và dừng tiến trình. Khi ghép Lịch sử và chặn mở trùng, Desk so họ CLI cùng mã phiên mới nhất từ hook. Nếu chưa có mã từ hook thì chỉ phiên đã tiếp tục có mã gốc để so. Khi một lượt kết thúc, tiến trình có thể vẫn còn sống. Chỉ khi phiên dừng hẳn mới bỏ tệp MCP tạm và thư mục tạm của phiên.
- Khi tiến trình kết thúc, Desk giữ trong bộ nhớ mã phiên hợp lệ cuối cùng đã quan sát khi chạy. Hook đến muộn không đổi mã hoặc khôi phục câu hỏi cũ. Chỉ phiên còn hoạt động mới chặn tiếp tục theo mã này. Desk giữ chỗ theo mã lịch sử ngay khi nhận yêu cầu tiếp tục, trước khi tra bản ghi để yêu cầu trùng không tự chạy sau một lần mất kết nối. Lỗi trả lại chỗ cho lần thử tiếp theo do người dùng yêu cầu. Sau khi mở lại Desk, người dùng chọn bản ghi sẵn có trong Lịch sử. Desk không tự chạy lại tác vụ hoặc khôi phục nội dung PTY.
- `agent_sandbox` sinh profile Seatbelt từ worktree, khai báo của adapter và thư mục tạm, rồi bọc lệnh agent bằng `/usr/bin/sandbox-exec`. Phiên mới, phiên tiếp tục và phiên chờ setup đều đi qua chỗ này. Không dựng được sandbox thì agent không chạy. Xem [Sandbox của agent](security.md#sandbox-của-agent).
- `agents::launch_queue` nhận tối đa 64 lượt chờ, gồm cả yêu cầu IPC đang đợi luồng xử lý hoặc đang tra thư mục và lịch sử. Dừng tất cả vô hiệu hóa đăng ký trước khi các lượt này được cấp suất. Sau khi tra cứu xong, yêu cầu vào hàng chờ cấp suất. Desk chọn trong các yêu cầu đủ điều kiện. Mỗi nhà cung cấp đám mây là một nhóm. CLI nội bộ và máy chủ model là hai nhóm riêng. Nhóm chưa được cấp suất hoặc được cấp cách đây lâu nhất được ưu tiên, cùng mức thì lấy lượt vào hàng trước. Desk chỉ ghi nhớ lượt cấp gần nhất trong các yêu cầu đang chờ hoặc khởi tạo. Sau 5 giây chờ, lượt đủ điều kiện được ưu tiên theo thứ tự đến. Sau 30 giây trong hàng chờ cấp suất, Desk loại yêu cầu, trả khóa tiếp tục và báo lỗi để người dùng có thể thử lại. Nếu một lượt cùng nhà cung cấp giữ suất suốt thời gian chờ thì lỗi nêu tình trạng này. Thời hạn tính riêng cho từng lần xếp hàng, không tính bước chuẩn bị hay thời gian chạy setup. Desk không tự thử lại hoặc dừng lượt đã được cấp suất. Trong 8 lượt đang khởi tạo, tối đa 2 dùng cấu hình máy chủ model của adapter và tối đa 1 tiếp tục phiên. Khi máy cho phép 8, 4 hoặc 1 lượt, giới hạn thông thường của mỗi nhà cung cấp đám mây là 4, 2 hoặc 1 lượt tương ứng. Desk nhóm theo tên nhà cung cấp trong cấu hình sau khi bỏ khoảng trắng hai đầu và chuyển sang chữ thường, kể cả khi các agent dùng hồ sơ khác nhau. Các giới hạn này áp dụng cho từng bộ quản lý agent. Phiên đã mở và thời gian chờ setup không chiếm suất. Sau setup, Desk xin suất lại và kiểm tra quyền trước khi chạy. Nếu cấu hình agent hoặc mức quyền chung đã thay đổi trong lúc chờ, Desk dừng lượt mở và yêu cầu thử lại. Dừng phiên hủy lượt sau setup của phiên đó. Dừng tất cả từ chối lượt mới, hủy hàng chờ và đợi các lượt đã lấy suất hoàn tất trước khi dừng các phiên. Yêu cầu tạo hoặc tiếp tục chưa có mã phiên chỉ hủy được cùng hàng chờ.
- Khi máy cho phép 8 lượt và cả 4 lượt đang khởi tạo cùng toàn bộ hàng chờ cấp suất đều thuộc một nhà cung cấp đám mây, Desk cho một yêu cầu đủ điều kiện đã chờ 1 giây mượn suất thứ 5. Trong 5 giây từ lần mượn gần nhất, riêng nhóm vừa mượn có ngưỡng chờ 250 ms. Desk kiểm tra lại điều kiện khi thức dậy, giữ giới hạn tiếp tục phiên và không thu hồi suất đã cấp. Bộ đếm `borrowed` là phần đã mượn trong `granted`, dùng chung cửa sổ thống kê và không làm tăng mẫu số lần thứ hai.
- Trên macOS, mỗi nhịp đo của Desk (khoảng 2 giây), bộ giám sát lấy PID của PTY agent còn sống rồi duyệt theo quan hệ cha con. Thư viện Rust `libproc` đọc đúng cây tiến trình và `sysctl` lấy tần số đồng hồ phần cứng mà không chạy thêm lệnh hoặc đọc danh sách ứng dụng, tham số và môi trường. Mỗi phiên xét tối đa 128 PID. Sau khi đọc quan hệ cha con, Desk kiểm tra lại thời điểm khởi tạo của cả hai tiến trình. Nếu một PID đổi chủ hoặc không đọc lại được, Desk bỏ nhánh con và tăng `incomplete`. Tiến trình đã tách khỏi cây hoặc sống trọn giữa hai mẫu có thể không xuất hiện. `incomplete` đếm lỗi đọc hoặc nhánh bỏ qua, bộ nhớ khi đó chỉ là phần đo được. Tổng physical footprint có thể tính trùng vùng chia sẻ.
- `AgentSupervisor::resources(id)` trả mẫu trong RAM của phiên đang chạy, hết hiệu lực sau 6 giây. CPU tính theo một lõi và có thể vượt 100%. Để trống CPU khi thiếu tần số, thiếu một trong hai mẫu đầy đủ, đổi PID hoặc thời điểm khởi tạo tiến trình, hay bộ đếm lùi. Ba mẫu liên tiếp CPU từ 90% một lõi hoặc bộ nhớ từ 1 GiB đặt cờ chẩn đoán tương ứng. Desk không tự dừng phiên hoặc thay đổi số suất theo các cờ này.
- `AgentSupervisor::scheduler_metrics()` đọc số lượt đang chuẩn bị, tổng số suất cho phép theo tải máy, số đang giữ suất và số chờ cấp suất. Hai số cuối có cả thống kê theo nhóm. Mỗi bộ quản lý giữ trong RAM 256 lượt cấp suất hoặc hết hạn gần nhất, dùng chung cửa sổ cho mọi nhóm. P50 và P95 lấy hạng làm tròn lên của thời gian từ lúc xếp hàng tới lúc cấp suất hoặc báo hết hạn, gồm cả lượt được cấp ngay. Tỷ lệ hết hạn bằng số hết hạn chia tổng hai loại. Khi chưa có mẫu, các phân vị và tỷ lệ để trống. Số mẫu bị thay thế và số lượt bị hủy trong hàng chờ được đếm riêng từ lúc tạo bộ quản lý. Lượt đang chuẩn bị hoặc bị từ chối trước khi xếp hàng không vào mẫu. Desk nhả khóa trước khi nhóm và sắp xếp. Dữ liệu chỉ gồm nhóm cấp suất, thời gian và kết quả, không ghi tệp hoặc gửi ra ngoài.
- Trên macOS, Desk dùng lại mẫu CPU và mức áp lực bộ nhớ của bộ theo dõi tài nguyên. Tổng CPU người dùng và hệ thống từ 85% hoặc cảnh báo bộ nhớ hạ giới hạn xuống 4 lượt, trong đó tối đa 1 lượt dùng máy chủ model. Từ 95% hoặc áp lực bộ nhớ nghiêm trọng chỉ còn 1 lượt. Các mức này chỉ áp dụng khi cấp suất mới. Desk giữ các lượt đã cấp, giới hạn tiếp tục phiên và thứ tự hàng chờ. CPU và RAM có bộ đếm phục hồi riêng. Sau 3 mẫu mới liên tiếp báo mức nhẹ hơn, nguồn đó hạ một bậc hạn chế. CPU phải xuống dưới 70% mới được tính là mẫu phục hồi. Áp lực RAM chỉ tính khi có số đo mới từ macOS. Mỗi mẫu hết hiệu lực sau 15 giây. Desk dùng mức hạn chế cao hơn trong các nguồn còn hiệu lực và trở về giới hạn 8 và 2 khi cả hai hết hạn.
- `agents::catalog` gộp các yêu cầu làm mới đang chạy cho cùng agent và cùng nguồn. CLI được nhận diện bằng đường dẫn, inode và thời điểm sửa. Server tại máy được nhận diện bằng địa chỉ loopback. Đổi địa chỉ thì danh mục cũ không còn hiện. Mỗi lần làm mới sau khi lượt trước đã xong sẽ hỏi lại nguồn. Không ghi cache ra đĩa hay tự dò nền.
- Danh mục giữ thứ tự nguồn và lập chỉ mục theo mã model. Mã trùng làm hỏng lượt dò. Sau lỗi hoặc sau 15 phút, tên cũ có thể dùng làm gợi ý nhưng Desk không dùng năng lực cũ để bật Fast. Người dùng cần làm mới để xác nhận lại. Mốc thời gian dùng đồng hồ đơn điệu.
- `agents::registry` quản lý cấu hình và danh sách model. `agent_launch::adapter` nhận diện CLI bằng tên tệp chương trình. Tên người dùng đặt và nhà cung cấp hiển thị có thể khác với tên CLI. Khi tiếp tục phiên, Desk kiểm tra họ của chương trình đã lưu có khớp nguồn bản ghi. Nếu đổi sang CLI khác, Desk từ chối trước khi truyền mã phiên. Chương trình chưa được nhận diện vẫn chạy được trong terminal bằng tham số đã lưu, không tự nhận cờ hay server MCP.
- Mỗi CLI khai báo riêng việc có sẵn trong danh sách mặc định, bộ cờ, lệnh hỏi model hoặc máy chủ model, cách tiếp tục phiên, cách nhận server MCP, tệp cấu hình MCP, thư mục trạng thái được ghi và nơi chạy mạng (`Cloud` hoặc `Local`). Chỉ gắn lệnh hỏi model khi có nơi hiển thị danh sách. CLI có thể nhận server mà không cần FLOW đọc hay sửa cấu hình của nó.
- opencode chạy model tại máy. `agent_launch` ghép quyền, địa chỉ model và model vào `LaunchConfig`, `mcp_delivery` thêm server MCP, rồi `agents::supervisor` truyền kết quả qua `OPENCODE_CONFIG_CONTENT`. Địa chỉ model là mục `model.endpoint` mà khung Hỏi mã cũng dùng, và phải là loopback. Danh sách model lấy từ `/v1/models` của máy chủ đó. Xem [opencode với model tại máy](security.md#opencode-với-model-tại-máy).
- Khi thêm một CLI, đăng ký họ trong `agent_launch/adapter.rs` và đặt các quy ước riêng ở module cùng thư mục. Kiểm tra cờ người dùng đã nhập, cảnh báo toàn quyền, danh sách model, tiếp tục phiên và MCP bằng test với CLI giả. Desk chỉ liệt kê và cho cài hook khi adapter khai báo `hook_path`. OpenCode hỗ trợ tiếp tục phiên và MCP nhưng chưa có hook. Antigravity CLI chưa có hook và chưa nhận server MCP dùng chung. Đọc lịch sử và thống kê dùng nguồn dữ liệu riêng. Mọi quyền đọc, ghi hay chạy mới phải được duyệt theo [điều kiện cho Desk](security.md).
- Server MCP dùng chung nằm ở mục `mcp_servers` của tệp cài đặt. Khi khởi chạy hoặc tiếp tục một phiên, `mcp_delivery` thêm cờ cho Claude hoặc Codex, hoặc thêm khoá `mcp` vào cấu hình của opencode, theo agent và repo của cây; cấu hình của agent không bị sửa. Codex đã có server cùng tên thì server của FLOW mang tên `<tên>-2`, vì Codex gộp hai mục trùng tên và báo lỗi khi khác kiểu.
- Người dùng chọn thư mục bằng tham số khi mở Desk hoặc hộp thoại của hệ điều hành. Trang không gửi được thư mục gốc.
- `read_file` chỉ mở tệp mà `search_stream` đọc được; `workspace` tự kiểm đường dẫn.
- `list_files` chỉ đọc tên tệp của một worktree, đi qua `Place::find`, dừng ở 20.000 tệp và đếm phần không hiện theo lý do. Tệp nhị phân hoặc quá lớn vẫn có tên vì nội dung chưa được đọc; mở ra mới báo lý do. Repo lồng bên trong không được đi vào. Trang đọc lại mỗi lần mở bảng Đi tới, giữ trong bộ nhớ và bỏ danh sách của worktree không còn cần; việc tìm khớp chạy ở trang.
- Giao diện có một màn Workspace gồm cây worktree và phiên agent, nhóm tab ở giữa, khung terminal ở dưới và các khung Tệp, Tìm mã, Thay đổi, Nhận xét ở bên phải. Tổng quan và Cài đặt là trang quản lý, có `PageHeader` và chiếm cả vùng chính. Đổi màn không làm mất phiên hay bố cục.
- `reviewItems` chọn mỗi cây một phiên đã xong hoặc dừng mà thay đổi chưa được nghiệm thu; cây Worktree và danh sách Agent vẽ ký hiệu diff ở phiên đó. Bảng `AgentRequest` xem trước nhiệm vụ cùng ngữ cảnh được chọn từ tệp, tìm kiếm hoặc terminal, hiện ký hiệu nơi chạy kèm nhà cung cấp trong tooltip và yêu cầu chọn phiên nhận khi có nhiều agent. Gửi qua IPC terminal đang có, đọc lại các đoạn lấy từ tệp bằng `recheckContext`, dừng để hỏi khi nội dung đã đổi, kiểm lại danh tính và worktree của phiên trước và sau khi dán. Khi chưa xác minh đầu vào, mở đúng phiên để người dùng kiểm tra và tự nhấn Enter. Chỉ hiện biên nhận bàn giao khi Desk đã gửi Enter. Không gửi tự động hoặc tự chạy lại khi lỗi.
- Nghiệm thu trong Nhận xét tách ba điều: tiến trình agent, kết quả kiểm tra do người dùng ghi nhận và duyệt diff so với nhánh gốc. `ReviewProgress` chỉ nằm trong bộ nhớ theo thư mục và worktree, được bỏ hiệu lực khi commit hoặc metadata tệp thay đổi. Diff được đọc lại khi các metadata đó đổi, kể cả khi số tệp không đổi. Sau khi agent cuối cùng dừng, mỗi lần đọc thành công diff của cây hiện tại so với nhánh gốc, Desk đối chiếu lại trạng thái Git một lần và báo thay đổi qua kênh theo dõi nhánh mà không bật lại vòng đọc nền. Nhận xét cũ vẫn được giữ để đối chiếu và đánh dấu khi dòng đã thay đổi.
- Bố cục được nhớ theo từng thư mục trong phần `interface` của tệp cài đặt ([ADR-0013](../decisions/ADR-0013-personal-settings-file.md)), tối đa 20 thư mục gần nhất. `settings` là nơi duy nhất ghi tệp này và giữ nguyên mục nó không biết.
- `search_stream` nhận danh sách worktree cần tìm; vắng thì tìm cả thư mục đang mở. Desk che bí mật trên cả tệp trước khi tìm.
- `search_stream` gửi các lô hit trong lúc quét trang đầu qua kênh Tauri; `cancel_search` dừng truy vấn cũ khi câu tìm đổi. Trang kế chỉ gửi kết quả sau khi tính đúng con trỏ.
- Workspace, Tổng quan, terminal và agent dùng dữ liệu thật. Hai mục Chia sẻ và Harness ở thanh trạng thái còn là dữ liệu mẫu, có ghi rõ trên màn hình.
- Mã worktree là đường dẫn tính từ thư mục đang mở, hoặc đường dẫn đầy đủ khi cây nằm trong thư mục worktree đã chọn; `places` đổi mã thành thư mục. `git` từ chối đường dẫn ra ngoài, liên kết tượng trưng và thư mục không phải worktree của chính repo đó.
- Nhận xét soát diff giữ trong bộ nhớ của trang, đóng Desk là mất. Trang gộp thành văn bản yêu cầu rồi dán vào phiên agent của worktree đó khi người dùng bấm gửi.
- `branches` chụp điểm xuất phát của cây trước khi agent chạy và chỉ giữ trong bộ nhớ. Cây có agent đang chạy thì một luồng đọc nhánh mỗi giây, bằng `poll` của `branch_trail`; tệp ref không đổi và không có tệp nhánh mới hay mất thì không chạy git, 30 giây đối chiếu đầy đủ một lần. Có thay đổi thì đẩy cả danh sách cây qua kênh của `watch_branches`; trang không hỏi lặp. Agent cuối cùng của cây dừng thì đọc thêm một lần rồi nghỉ; đóng Desk thì dừng mọi luồng.
- `file_changes` gán tệp đã đổi cho phiên agent, chỉ giữ trong bộ nhớ. Giờ đổi là giờ sửa của tệp, so với các khoảng agent chạy. Có agent đang có đầu ra (trạng thái `running`) thì gán cho mọi agent như vậy, không thì cho mọi agent đang chờ. Tệp bị xoá, hoặc hiện ra với giờ sửa cũ hơn lần đọc trước, thì lấy lúc phát hiện. Tệp đã bẩn lúc agent bắt đầu giữ giờ sửa cũ nên không gán cho agent đó. Khi nhật ký sửa tệp giải thích được toàn bộ thay đổi của tệp từ điểm xuất phát của nhánh, danh sách chỉ nêu các phiên đã xác minh và không đoán theo giờ nữa. Còn một dòng không rõ nguồn, hoặc tệp đã khác điểm xuất phát trước lần sửa đầu tiên được ghi, thì vẫn đoán. Kết quả xác minh giữ tới khi giờ sửa của tệp hoặc điểm xuất phát đổi, kể cả khi phiên tác giả đã đóng.
- `folder_changes` chỉ đọc tệp có giờ sửa sau lúc agent đầu tiên bắt đầu trong thư mục không git, lọc và đếm mục bỏ qua bằng luật của `list_files`, và gán tệp cho phiên agent theo khoảng chạy.
- Theo [ADR-0018](../decisions/ADR-0018-desk-update-check.md), cửa sổ chính đọc công tắc kiểm tra bản mới khi mở. Nếu bật, trang yêu cầu Rust kiểm ngay và mỗi 24 giờ. Rust đọc lại công tắc trước khi chạy curl ở luồng nền, so phiên bản và giữ một mục bản mới trong bộ nhớ của Hộp tin. Tắt hoặc đóng cửa sổ thì huỷ lần kiểm đang chạy và xoá mục này. Chỉ khi bấm thông báo, Rust mới mở trang tag đã kiểm bằng trình duyệt hệ thống.
- `inbox` so trạng thái của mọi phiên agent mỗi giây khi còn phiên chạy, ở một luồng riêng nên không phụ thuộc trang. Phiên chuyển sang `waiting`, `exited` hoặc `failed` thì thêm một mục; ở yên trạng thái cũ thì không. Mục nằm trong `inbox.json` cạnh `settings.json`, tối đa 200, phần bị bỏ được đếm. Trang nhận cả danh sách qua kênh của `watch_inbox`. Tệp hỏng thì được đổi tên thành `inbox.broken-<mili giây>.json`, danh sách mới bắt đầu và hộp tin nêu lý do; tệp không đọc được thì để nguyên và mục mới không được lưu. Hai Desk mở cùng lúc giữ hai danh sách riêng, bản ghi sau đè bản ghi trước.
- Tên tệp lấy từ `git status` mà `poll` vốn chạy. Đọc thêm một `git status` khi một agent từ đang chạy sang chờ hoặc kết thúc, và một `git diff --name-status` từ điểm xuất phát khi `HEAD` đổi. Tệp đổi mà không có hai việc đó thì chờ lần đối chiếu 30 giây.
- Bảng Thay đổi và hộp Git không chờ nhịp đó. Khi cửa sổ đang hiện, trang gọi `read_changes_revision` mỗi 3 giây cho cây đang xem: một `git status` cùng giờ sửa và cỡ các tệp nó nêu, trả về một mã băm. Mã đổi thì mới đọc lại thay đổi. Nhờ vậy sửa từ editor, terminal hay Git bên ngoài vẫn hiện, kể cả khi cây không có phiên agent.
- Danh sách worktree cũng được đọc nền khi cửa sổ đang hiện, để worktree, nhánh và số tệp đổi từ bên ngoài tự hiện mà không cần bấm vào cửa sổ. Mỗi lần đọc xong thì nghỉ ít nhất 3 giây và ít nhất 20 lần thời gian vừa đọc, nên thư mục nhiều repo không bị đọc liên tục.
- Gán theo giờ sửa là ước đoán, chỉ dùng cho tệp chưa xác minh hết: người dùng sửa tay lúc agent chạy vẫn tính cho agent, tệp bị sửa nhiều lần chỉ giữ lần cuối, và chuyển nhánh hay kéo commit về làm mới giờ sửa của nhiều tệp cùng lúc.
- Dòng nhánh thuộc về cây, không thuộc về phiên. Nhiều agent chung một cây dùng điểm xuất phát sớm nhất còn giữ; đóng phiên đó thì chuyển sang điểm kế tiếp. Agent mới vào một cây không còn agent nào chạy thì bắt đầu điểm mới. Riêng danh sách tệp tính từ điểm sớm nhất của các phiên chưa đóng, để phiên đã xong vẫn giữ tệp của nó.

### Dữ liệu agent trong bộ nhớ

Khi khởi tạo Desk, mỗi adapter có thể khai báo riêng `history` và `usage`. Cả hai chỉ nhận nguồn bản ghi mà lõi đã có bộ đọc. Claude và Codex khai báo cả hai. OpenCode có thể tiếp tục phiên theo mã nhưng chưa khai báo nguồn bản ghi. Tên hiển thị và tên nhà cung cấp không quyết định thư mục được đọc.

Desk truyền hai danh sách riêng vào `PastSessions` và `AgentUsage`. Mỗi bộ đọc loại nguồn trùng trước khi quét. Danh sách rỗng thì không quét thư mục nào. Lịch sử vẫn giới hạn theo vùng người dùng đã chọn (REQ-037). Thống kê còn yêu cầu bật riêng từng nguồn, mặc định tắt (REQ-042).

Một chương trình có thể hỗ trợ một hoặc cả hai luồng sau. Mỗi luồng có bộ giải mã riêng ở đầu vào. Lõi `agent_protocol` không cần biết tên chương trình, vị trí tệp hoặc định dạng JSON của hãng.

- Khi phiên chạy, `agent_hooks` đổi tín hiệu thành `ActivityUpdate` gồm mã phiên, thời điểm và hoạt động. Chỉ `Waiting` có câu hỏi. Trong cùng phiên, tín hiệu mới nhất thắng, cùng thời điểm thì lấy dòng sau. Desk đếm dòng lạ, quá cũ hoặc mang mốc tương lai. Kết quả dừng hay thoát của tiến trình luôn thắng tín hiệu. `Done` chỉ kết thúc một lượt, tiến trình có thể tiếp tục nhận lệnh.
- Khi người dùng mở Lịch sử, `transcripts` giải mã từng dòng thành các `ConversationEvent`. Chỉ khối văn bản được nhận diện mới trở thành lời nói. Sự kiện gọi công cụ, kết quả và suy luận không mang nội dung. `Conversation` đếm phần ẩn, ghép câu trả lời liền nhau, che bí mật trong văn bản, tiêu đề và tên nhánh trước khi tìm kiếm và phân trang.

Khi thêm nguồn, kiểm tra quyền theo [ADR-0016](../decisions/ADR-0016-desk-agent-companions.md). Với nguồn trực tiếp, ánh xạ các hoạt động và kiểm tra ưu tiên của tiến trình trong `desk/tests/agents.rs`. Với nguồn lịch sử, khai báo nguồn, bộ đọc thông tin đầu phiên và bộ giải mã sự kiện. Đối chiếu số lượt, số mục ẩn và kết quả tìm kiếm trong `tests/past_sessions.rs`. Không chuyển hội thoại sang MCP hoặc dùng lịch sử để tự phát lại hoạt động trực tiếp.

### Bản web khi phát triển

`ui/web.mjs` gộp giao diện bằng cùng cấu hình với app (`ui/bundle.mjs`), dựng crate `web/` rồi chạy nó. `flow-web` dựng Desk bằng `flow_desk::assemble` với Tauri thật, giữ cửa sổ `main` ẩn và chỉ hiện khi macOS cần hỏi.

- Lệnh: `ui/web/bridge.ts` đặt `window.__TAURI__` nên giao diện không biết mình ở trình duyệt. Mỗi lệnh là một POST có mã số và tên trang; lõi trả lời POST ngay, rồi gửi kết quả qua luồng. Mỗi lệnh kết thúc đúng một lần, bằng kết quả hoặc bằng lỗi. Trang mất luồng, bị trang khác thay hoặc yêu cầu hỏng giữa đường thì lệnh đang chờ báo mất câu trả lời: lệnh có thể đã chạy, và trang không tự gửi lại. Trang đã mất kết nối thì báo ngay là lệnh chưa được gửi.
- Luồng: một kết nối duy nhất chở kết quả lệnh, tin của mọi kênh và tín hiệu tải lại. Mỗi khung có loại, mã số, thứ tự và nội dung. Một kết nối cho tất cả vì trình duyệt giới hạn số kết nối tới một nguồn.
- Vòng đời: trang mới nối vào thì lõi chuyển quyền cho nó, rồi làm như khi cửa sổ tải lại trang. Chỉ trang đang giữ quyền [chạy được lệnh và nhận kết quả](security.md#bản-web-khi-phát-triển). Trang mất luồng gọi `/api/return` để khỏi tải lại vô ích, giữ tên cũ qua lần tải lại trong `window.name`, rồi nối luồng bằng tên đó. Cửa sổ ẩn cũng tải trang thông báo của nó, có khi sau lúc trình duyệt đã nối vào; lượt tải đó không được coi là trang tải lại (`PageInBrowser`), nếu không terminal đang xem sẽ ngừng nhận đầu ra. Lõi quyết định lại ở bước nối luồng, nên trang vào giữa hai bước vẫn giữ được quyền. Chỗ của trang gần nhất chỉ được coi là trống sau 5 giây, để trang đang tải lại không bị trang cũ hơn chen vào. Mất trang quá 5 giây thì lõi làm như khi cửa sổ chính đóng. `ui/web.mjs` dừng thì stdin của lõi đóng và Desk thoát theo đường thoát thường.
- Trang đọc chậm: khung chờ được đếm theo byte, gồm cả lượt đang ghi. Tin của kênh, trong đó có đầu ra terminal, chỉ được nhận khi tổng chờ chưa quá 64 MiB. Kết quả lệnh và tín hiệu của trang dùng được tới 128 MiB, nên đầu ra dồn không chiếm chỗ của chúng. Vượt trần thì lõi ngừng xếp hàng cho trang đó, ghi số byte chưa đọc ra stderr và đóng kết nối sau khi gửi phần đã xếp. Một kết quả lệnh quá 32 MiB trả lỗi có số byte thay cho nội dung.
- Thời hạn: mỗi 64 KiB phải ghi xong trong 10 giây, kể cả khi trả tệp; quá hạn thì đóng kết nối. Tối đa 64 kết nối cùng lúc, thêm nữa nhận 503. Mỗi terminal còn có trần riêng: Desk ngừng gửi khi trang chưa xác nhận 512 KiB, như trong app.

### Terminal và vòng đời tiến trình

Crate `terminal/` cung cấp lõi PTY cho Desk, tách khỏi các tầng module của `flow-local` và không được CLI sử dụng. Mỗi lần mở PTY đi lần lượt trong tiến trình, vì `openpty` của macOS [lỗi khi nhiều luồng cùng gọi](measurements.md#mở-nhiều-pty-cùng-lúc-2026-12-26).

Crate `quit/` trả lời macOS khi Dock, đăng xuất hoặc tắt máy muốn thoát Desk. Đây là crate duy nhất được dùng `unsafe` ([ADR-0015](../decisions/ADR-0015-unsafe-only-in-quit-crate.md)); việc hỏi người dùng nằm ở `desk/src/window.rs`.

- Theo [ADR-0028](../decisions/ADR-0028-session-host.md), PTY nằm trong một tiến trình giữ phiên, chạy từ cùng binary với tham số `--flow-session-host`. Desk mở nó ở terminal đầu tiên. Desk chạy từ `FLOW.app` thì `session_host/app.rs` tạo bản sao app FLOW Agents trong `agents/<mã băm của binary>` cạnh `settings.json`, ký ad-hoc rồi chạy qua một việc `launchd` tạm thời; bản sao đã có thì dùng lại. Desk chạy trực tiếp từ binary, như khi phát triển, thì mở nó làm tiến trình con. `Supervisor` và `Terminal` có cùng hàm dù phiên nằm trong tiến trình hay ở tiến trình giữ phiên, nên phần còn lại của Desk không cần biết. Mỗi yêu cầu là một tin JSON kèm byte thô trên Unix socket; yêu cầu chờ đầu ra giữ riêng một kết nối. Kết nối đầu tiên là kết nối giữ chỗ: Desk khác bị từ chối, và kết nối này đứt thì Desk sau nhận được tiến trình đó. Desk sau đã nhận thì mọi yêu cầu trên kết nối của Desk trước bị từ chối.
- Trang báo cho lõi terminal nào đang bị khuất: khung thu gọn, đang ở tab khác hoặc cả cửa sổ bị che. Terminal đang hiện nhận đầu ra ngay. Terminal bị khuất nhận mẩu đầu tiên sau lúc im cũng ngay, rồi gộp phần tiếp theo và gửi nhiều nhất hai lần mỗi giây; mở ra thì nhận phần còn lại liền. Mẩu từ 64 KB trở lên không chờ, để bộ đệm không đầy thêm. Chương trình hỏi terminal giữa lúc đang in và bị khuất có thể nhận câu trả lời chậm tới nửa giây.
- Khi đóng phiên, Desk dừng tiến trình, lấy mã thoát và bản sao đầu ra, rồi mới cho tiến trình giữ phiên quên. Nhật ký dòng sửa (`SessionImpactRegistry`) và kênh nhận lần sửa của agent cũng nằm ở tiến trình này. Desk hỏi qua `SessionImpacts`; mọi câu hỏi đi qua cùng một kiểu yêu cầu, kể cả khi test chạy không có tiến trình giữ phiên. Chưa có tiến trình giữ phiên thì chưa agent nào sửa gì; hỏi không được thì báo lỗi, không trả danh sách rỗng. Đọc đầu ra không được cũng báo lỗi, không trả đầu ra rỗng. Tiến trình giữ phiên hỏng thì phiên chuyển sang lỗi có nguyên nhân và terminal mở sau dùng tiến trình mới. Yêu cầu dừng, lấy kết quả kết thúc và đóng có hạn chờ 60 giây; các yêu cầu khác chờ tới khi có trả lời hoặc tiến trình giữ phiên mất, nên máy nghẽn hay vừa thức dậy không làm Desk tưởng agent đã kết thúc.
- Desk lấy shell từ `$SHELL`. Trang chỉ gửi đường dẫn tương đối; `workspace::locate_folder` tự ghép và kiểm.
- Đầu ra đi theo kênh riêng của từng terminal, mỗi lần chỉ gửi phần mới. Trang báo số byte đã hiện; quá 512 KiB chưa hiện thì Desk ngừng gửi, giữ tối đa 2 MiB mới nhất và đếm phần bị bỏ. Kênh này cũng báo tên tiến trình tiền cảnh khi tên đổi, đọc từ PTY và `ps`.
- Trang tải lại, cửa sổ chính đóng hoặc Desk thoát thì terminal và agent vẫn chạy. macOS có thể thu hồi tiến trình giao diện và Tauri tự nạp lại trang, nên `Terminals::leave_page` chỉ ngắt kênh cũ. Trang mới gửi lại tên tab qua `open_terminal` hoặc mã phiên qua `attach_agent` để nối vào đúng terminal đang chạy. Desk phát lại tối đa 1 MiB cuối, đếm phần không còn, và khi đã mất phần đầu thì đổi cỡ một dòng để chương trình tự vẽ lại màn hình.
- Khi mở terminal hoặc agent, Desk gửi kèm một hồ sơ JSON; tiến trình giữ phiên giữ hồ sơ trong RAM và không đọc nội dung. Mở lại Desk thì `restore` trong `desk/src/lib.rs` nhận mọi tiến trình giữ phiên chưa có Desk nào giữ, trước khi mở cửa sổ: `Terminals` nối lại tên tab, hai shell cùng tên tab (do hai Desk mở) thì shell sau được đặt tên mới, `AgentRuntime` dựng lại phiên, điểm xuất phát của cây và hook. Hồ sơ không đọc được hoặc tiến trình khác phiên bản giao thức thì hiện hộp cảnh báo, không bỏ qua. Socket còn lại mà không ai nghe nghĩa là tiến trình giữ phiên đã bị dừng lúc Desk đóng: Desk báo một lần rồi xoá, trừ khi nó có từ trước lần bật máy này. Điểm xuất phát lớn hơn 2 MiB không được giữ, khi đó cây báo thiếu điểm xuất phát.
- Khi mở một thư mục, trang gọi `list_terminals` để hỏi shell nào đang chạy ở đó. Shell chưa có tab trong bố cục đã lưu được thêm tab vào khung Terminal của đúng cây, nên không shell nào chạy mà không thấy. Shell do Desk 0.2.0 trở về trước mở không ghi thư mục nên không có trong danh sách này.
- Desk rời đi mà không còn terminal nào chạy thì tiến trình giữ phiên thoát. Còn thì nó sống tới khi terminal cuối cùng thoát; agent đã kết thúc vẫn được giữ mã thoát và đầu ra tới khi một Desk xác nhận. Desk chỉ xác nhận sau khi mục trong hộp tin đã ghi xuống đĩa, hoặc khi người dùng đã tắt loại mục đó; đọc mã thoát thôi thì chưa tính. Bản sao FLOW Agents cũ không còn việc `launchd` nào dùng thì bị xoá khi mở Desk.
- Shell đã thoát thì tab mở shell mới khi người dùng xem tới. Tiến trình canh, chạy từ cùng binary với tham số `--guard-terminals`, dọn phần còn sót khi tiến trình giữ phiên bị buộc thoát.
- Khi nhiều terminal cùng dừng trong một tiến trình, các yêu cầu đang chờ cùng loại phép quét dùng chung kết quả của lượt kế tiếp. Yêu cầu đến sau khi lượt quét bắt đầu phải đợi lượt mới. Mỗi phiên tự xác định cây cần dừng. Trên macOS, kết quả dùng chung của phép dò môi trường chỉ chứa thẻ phiên và PID. Không lưu kết quả hay lỗi để dùng lại ở lượt sau.
- `ui/` dùng xterm.js để vẽ. `freezePrototype` khoá `Object.prototype`, nên `ui/frozenPrototype.mjs` đổi một phép gán của xterm lúc build; xterm đổi cách viết thì build dừng.

`search_path` hỏi shell đăng nhập của người dùng một lần lúc mở để lấy `PATH`; việc tìm agent chờ câu trả lời, còn cửa sổ, terminal và theo dõi nhánh thì không. Agent chạy với `PATH` này.

Agent dùng cùng `Supervisor` có trình canh với terminal; `attach_agent` nối đầu ra của phiên vào trang theo cùng cách. Phiên agent sống tới khi người dùng dừng, chọn dừng tất cả, đăng xuất hoặc tắt máy. Khi hook được bật, Desk thêm lệnh hook vào cấu hình Claude hoặc Codex sau khi sao lưu, rồi truyền mã phiên và đường dẫn tệp trạng thái bằng biến môi trường lúc chạy. Hook ghi JSONL cục bộ; IPC ghép trạng thái và câu hỏi gần nhất vào phiên. Tạo/xoá worktree dùng Git với hook, fsmonitor, attributes, filter và diff driver bị vô hiệu hoá. Thư mục được phép lấy từ repo đang mở và thư mục worktree trong `settings.json`; không lấy từ git metadata.

### Phiên sống tới khi nào

Bảng này gom quyết định của [ADR-0028](../decisions/ADR-0028-session-host.md) và [ADR-0030](../decisions/ADR-0030-desk-in-browser-for-development.md). "Kết thúc có chủ ý" là việc dự kiến; "mất phiên" là lỗi phải báo.

| Việc xảy ra | App đóng gói | `npm run web` khi phát triển |
|---|---|---|
| Đóng cửa sổ hoặc trang, thoát, cập nhật, Desk lỗi hay bị buộc thoát | Phiên chạy tiếp, mở lại thì nối lại | Như bên trái, kể cả khi dựng lại lõi |
| Máy ngủ rồi thức | Phiên chạy tiếp. Câu trả lời đang viết dở có thể bị CLI cắt vì mất kết nối; cuộc trò chuyện còn nguyên và nhận việc tiếp được | Như bên trái, nếu nơi mở lệnh không dừng nó |
| Nơi mở lệnh, như terminal hoặc phiên agent khác, kết thúc bình thường | Không liên quan, tiến trình giữ phiên thuộc `launchd` | Phiên chạy tiếp |
| Nơi mở lệnh dừng mọi tiến trình con của nó | Không liên quan | Phiên kết thúc cùng. FLOW không hứa giữ và không né việc dọn đó; Desk mở sau báo đã dừng |
| Tiến trình giữ phiên bị lỗi hoặc bị buộc thoát | Mất phiên: Desk đang mở báo lỗi trên từng phiên, Desk mở sau báo một lần | Như bên trái |
| Dừng mọi agent và thoát | Kết thúc có chủ ý | Kết thúc có chủ ý |
| Đăng xuất, khởi động lại, tắt máy | Kết thúc có chủ ý. Desk đang mở thì hỏi trước. Phiên không tự mở lại. Mở FLOW sau khi đăng xuất thì có thể thấy thông báo đã dừng; sau khi khởi động lại thì không | Như bên trái |

Cuộc trò chuyện của agent vẫn nằm trong bản ghi của CLI đó, nên mở tiếp từ Lịch sử được. Đầu ra của terminal chỉ nằm trong RAM nên mất cùng tiến trình giữ phiên.

### Lịch sử nhánh trong một lần làm mới

Desk dùng HEAD, danh sách nhánh và chiều dài reflog của cùng lần thăm dò. Khi dựng lịch sử, chỉ xét phần reflog đến mốc này. Nếu tệp bị rút ngắn, HEAD cuối không trùng hoặc cây khác, trả lỗi. Dòng có đúng HEAD nhưng thiếu thông điệp vẫn tính vào số dòng chưa nhận diện. Điểm xuất phát và thao tác đọc lịch sử độc lập của CLI giữ nguyên.

## Tìm kiếm theo từ khoá

Theo [ADR-0023](../decisions/ADR-0023-declaration-chunks.md), `declarations` chia tệp Rust, TypeScript, JavaScript, Python và Go thành vùng theo khai báo, dựa vào biểu thức chính quy và mức thụt dòng. Vùng gồm cả chú thích và thuộc tính đứng ngay trước. Lớp, `impl`, `trait`, module dài hơn 40 dòng được tách thành phần đầu và từng thành viên; ngắn hơn thì để nguyên. Tệp không quá 40 dòng là một đoạn. Các hằng, trường và bí danh kiểu liền nhau gộp chung tới 40 dòng. `search` chia vùng dài hơn 40 dòng thành cửa sổ tối đa 40 dòng. Từ mốc thứ hai, mỗi mốc cách đầu vùng một bội số của 32 dòng và có thể lùi tối đa 4 dòng để bắt đầu ngay sau dòng trống gần nhất. Độ lùi không cộng dồn và cửa sổ cuối phải giữ dòng cuối vùng. Tệp ngôn ngữ khác và phần mã nằm ngoài khai báo cũng dùng cửa sổ này.

Mỗi từ truy vấn có trong tên khai báo của đoạn được cộng `NAME_WEIGHT` = 10 vào tần suất, cùng cách với `PATH_WEIGHT` = 3 cho đường dẫn. Điểm vẫn nhân với trọng số của từ như dưới đây. Mọi cửa sổ của một hàm dài đều mang tên hàm đó.

Theo [ADR-0021](../decisions/ADR-0021-vietnamese-search.md), trước khi tính BM25, lõi tra cụm dài nhất từ trái sang phải trên câu gốc, tối đa bốn từ. Ưu tiên cụm khớp dấu, thử lại không dấu cho cụm nhiều từ. Từ tiếng Anh được tách và rút gọn giống từ trong mã. Mỗi từ chỉ tính một lần với trọng số 1 nếu đã có trong truy vấn, 0,75 nếu thêm từ từ điển.

Riêng CLI `search --rewrite` gọi `rewrite` với câu gốc qua `LlamaServer` như `ask`. Model sinh JSON theo schema ở nhiệt độ 0, tắt suy nghĩ. `SearchQuery` tách định danh, rút gọn từ và chỉ thêm những từ chưa có sau lớp từ điển. Mỗi từ mới có trọng số 0,85. Lõi tìm kiếm chỉ nhận chuỗi, vẫn dùng được độc lập với model theo REQ-006. Tìm mặc định, MCP và `ask` giữ cách tính của lớp 1.

Từng đoạn trong `locales`, `locale`, `i18n`, `lang` hoặc tệp `messages.*` nhận hệ số 0,1. Tệp `.js`, `.cjs`, `.mjs` ở gốc gói nhận thêm hệ số 0,25 nếu có tệp `.ts`, `.tsx`, `.cts` hoặc `.mts` tương ứng dưới `src` trong cùng gói. So cả đường dẫn tương đối sau khi bỏ đuôi.


Khi truy vấn không nhắc đến bài thử, ví dụ hoặc benchmark, các tệp nhận diện theo tên và thư mục của các nhóm này có hệ số 0,6. Ví dụ, `tests/rules.rs` và `rules.spec.ts` vẫn có thể xuất hiện khi tìm một hàm, nhưng ít lấn át phần triển khai. Truy vấn có từ tương ứng như “kiểm thử” hoặc “ví dụ” bỏ hệ số này. Tên đường dẫn chỉ là dấu hiệu, có thể nhận nhầm mã sản phẩm đặt trong thư mục bài thử.

Với truy vấn nhiều từ về hành vi, nếu hai đoạn đứng đầu trong cùng tệp Rust có trọng số 1 đều là hàm `#[test]` cùng gọi một hàm, lõi ưu tiên đoạn khai báo hàm đó. Tên ca thử sau khi bỏ tiền tố `test_` phải trùng tên hàm hoặc bắt đầu bằng tên hàm và dấu `_`. Lời gọi trực tiếp phải đứng đầu dòng sau khoảng trắng hoặc ngay sau dấu mở thân hàm. Chỉ áp dụng khi có đúng một đoạn khai báo phù hợp trong các đoạn khớp còn lại. Hàm nhận điểm của ca thử đầu, ca đó nhận điểm của ca thứ hai và ca thứ hai nhận điểm cũ của hàm. Tập điểm của tệp và giới hạn hai đoạn giữ nguyên. Khi bằng điểm, thứ tự vẫn theo đường dẫn và dòng. Đây là cách nhận diện theo văn bản, chưa phân giải phạm vi tên trong Rust. Truy vấn một định danh hoặc tìm ca thử, ví dụ, benchmark giữ thứ tự cũ.

## Truy xuất cho hỏi đáp

Nếu cả 30 dòng khớp đầu tiên của `grep` đều thuộc một tệp, `ask` tìm thêm một đoạn giải thích ở tệp khác trong cùng phạm vi. Mỗi tệp sau chỉ xét 30 dòng khớp đầu. Trong phần xem trước có chứa chuỗi tìm, đếm các từ khác nhau chỉ gồm chữ cái, tách theo khoảng trắng và không phân biệt hoa thường. Chọn dòng có nhiều từ nhất, tối thiểu năm từ. Khi bằng điểm giữ dòng gặp trước. Dòng này cùng tối đa bốn dòng mỗi phía thay số dòng tương ứng ở cuối danh sách. Tổng vẫn tối đa 30 dòng. Các dòng khớp trong đoạn thay thế không bị tính là đã bỏ. Dòng rút ngắn vẫn không được dẫn. Nếu không có dòng đủ điều kiện, giữ nguyên danh sách đầu.

Trong một câu hỏi, `grep` dùng lại bản xem trước của cùng chuỗi và phạm vi sau khi chuẩn hóa như lúc tìm. Chỉ giữ kết quả hợp lệ, kể cả khi không có dòng khớp. Lượt lặp vẫn tính vào giới hạn đọc và giữ nguyên các dòng cùng số đếm. Khi có đúng một dòng khớp đầy đủ, lượt kế tiếp nhận thêm lời nhắc đổi cách tìm hoặc trả lời nếu đã đủ căn cứ. Nếu hết lượt đọc hoặc thiếu ngân sách, bỏ lời nhắc. Bộ nhớ đệm chỉ tồn tại trong câu hỏi này. Lời nhắc không cấp quyền trích dẫn.

`ask` ghép nhiệm vụ và luật Harness, rồi cho model gọi từng thao tác. `retrieval` tìm BM25 kèm định nghĩa, tìm chuỗi không phân biệt hoa thường, nhận diện khai báo bằng biểu thức chính quy hoặc mở khoảng dòng. Danh sách khai báo có thể thiếu hàm nhiều dòng. Khi trùng đường dẫn chuẩn hoá, lệnh dừng trước khi gửi dữ liệu.

Khi tìm cho `ask`, nếu đã lấy hai đoạn của cùng tệp mà vẫn gặp kết quả của tệp đó trước khi đủ số đoạn yêu cầu, `retrieval` giữ tối đa hai khoảng dòng không chồng lấp từ các kết quả bị giới hạn. Nếu tệp có dòng đã hiện và khoảng đó chưa hiện đầy đủ, lượt kế tiếp có thể nhận đường dẫn và số dòng để đọc tiếp. Các đoạn bị giới hạn vẫn được đếm. Gợi ý không thay nội dung xem trước và không cấp quyền trích dẫn. Khi thiếu ngân sách, `ask` thử lại yêu cầu gốc bỏ phần gợi ý trước khi xử lý trường hợp hết chỗ. Lượt bắt buộc trả lời không có gợi ý.

Trong cùng một câu hỏi, `ask` ghi riêng các dòng của từng tệp đã trả đầy đủ qua `read`. Sau một lần `grep` lặp có duy nhất một dòng khớp đầy đủ, model có thể mở đoạn quanh dòng đó. Nếu thao tác kế tiếp là `read` chứa đúng vị trí khớp và tất cả các dòng trả về đều đã có trong tập này, lượt sinh tiếp theo nhận lời nhắc kiểm tra xem đã đủ bằng chứng để trả lời chưa. Model vẫn nhận nguyên đoạn, có thể đọc lại và mỗi lượt vẫn tính vào giới hạn 16. Kết quả có dòng bị lược hoặc rút ngắn không được dùng để nhận diện lượt lặp. Các thao tác xem trước không tính là `read`. Lời nhắc không thay đổi quyền trích dẫn, được bỏ khi thiếu ngân sách và không kèm theo lượt bắt buộc trả lời.

Khi một khoảng trích dẫn dài hơn 24 dòng, `ask` bổ sung chi tiết nếu không thể đọc thêm hoặc nếu phản hồi lỗi chưa nêu lý do. Chỉ lượt sửa kế tiếp nhận số thứ tự của ý và trích dẫn trong bản nháp, dòng đầu, dòng cuối và độ dài. Model cần kiểm lại lập luận, nêu rõ điều kiện áp dụng và chọn đoạn ngắn chứng minh từng ý. Nếu thiếu ngân sách, bỏ lời nhắc trước khi bỏ phản hồi gốc. FLOW không tự cắt khoảng trích dẫn và không tính lời nhắc là nguồn.

Chỉ ghi nhận những dòng hiển thị đầy đủ trong yêu cầu đã gửi. Gộp các dòng liền nhau theo tệp. Trước mỗi lần sinh, `runtime` đếm token sau khi áp mẫu chat, dành 1.536 token đầu ra, thêm 256 khi bật suy nghĩ và 64 dự phòng. Ngân sách không vượt ngữ cảnh máy chủ. Khi thiếu chỗ, bỏ kết quả cuối và báo để model trả lời ngay. Nếu vẫn thiếu, giữ các ý đã xác nhận. Xem [ADR-0011](../decisions/ADR-0011-citations-from-quotes.md).

Khi đối chiếu từng ý, `ask` đánh dấu các dòng được dẫn và cho model xem tối đa 15 dòng lân cận mỗi phía. Nếu sau từ riêng “chỉ” hoặc “only” trong cùng câu có từ nối “và”, “hoặc”, “and” hoặc “or”, `ask` nhắc model tìm trường hợp khác có thể bác bỏ kết luận loại trừ. Khi nhận diện danh sách, dấu chấm kèm khoảng trắng, dấu hỏi, dấu chấm than và xuống dòng kết thúc câu. Dấu chấm trong số phiên bản vẫn thuộc câu. Lời nhắc áp dụng riêng cho phát biểu đó.

Nếu câu hỏi chứa từ riêng “nhánh”, “branch” hoặc “branches” và ít nhất một trích dẫn có từ riêng `return`, `ask` còn nhắc model áp dụng các điều kiện trong mã cho đầu vào và so sánh giá trị trả về với phát biểu trong một câu ngắn. Cách nhận diện dựa trên từ nên có thể khớp cả `return` trong chuỗi hoặc chú thích. Model vẫn quyết định ý có căn cứ hay không. Dòng lân cận không tự trở thành trích dẫn. Khi lời nhắc làm vượt ngân sách, `ask` bỏ các lời nhắc này và đếm lại yêu cầu gốc trước khi báo thiếu chỗ.

## MCP chỉ đọc

Theo [ADR-0012](../decisions/ADR-0012-mcp-stdio.md), mỗi client gọi cùng lõi Rust qua stdio. FLOW kiểm tra repo và quyền, lấy dữ liệu qua các nguồn hiện có, lọc trước khi ghép ngữ cảnh rồi kiểm tra kết quả trước khi trả. Giao diện MCP không chuyển nguyên tham số thành lệnh CLI. Công cụ trạng thái chỉ cho biết khả năng sẵn sàng, không trả toàn bộ báo cáo máy.

Khi thêm công cụ, khai báo tên, mô tả, kiểu đầu vào và hàm xử lý trong bảng `TOOLS` của `mcp_tools`. Cùng bảng này sinh danh sách và chọn hàm theo tên. Mỗi công cụ kiểm tra tham số riêng, chỉ nhận quyền từ tiến trình. `mcp_protocol` quản lý bắt tay, giới hạn dòng và vòng đời stdio. `mcp_access` kiểm tra danh tính thư mục cùng tệp quyền riêng. Desk dùng chung bộ đọc quyền và giao thức này cho mục FLOW dựng sẵn theo [ADR-0020](../decisions/ADR-0020-mcp-follows-session-worktree.md). Khi mở hoặc tiếp tục, Desk xác định repo gốc và kiểm tra vị trí phiên trong thư mục worktree đã chọn. Chế độ stdio của chính chương trình Desk nhận hai đường dẫn cố định. Các mục do người dùng thêm vẫn giữ lệnh và tham số đã lưu.

## Bất biến

1. Model chỉ chạy trên máy này. Địa chỉ ngoài loopback bị từ chối ngay khi phân tích tham số.
2. Không bỏ nội dung lặng lẽ. Tệp hoặc thư mục bị bỏ qua, dòng bị che, đoạn không vừa ngân sách đều được đếm hoặc nêu tên.
3. Luật mức critical không vừa ngân sách thì báo lỗi, không cắt.
4. Nội dung repo là dữ liệu, không phải chỉ dẫn cho model.
5. FLOW chạy được khi không có FLOW Harness.

## Bằng chứng cho các ranh giới

| Bất biến và quyết định | Nơi chịu trách nhiệm | Kiểm tự động | Phạm vi bằng chứng |
|---|---|---|---|
| Tệp trong phạm vi cho phép, bí mật không vào ngữ cảnh (REQ-014, REQ-018, ADR-0012) | [workspace](../../src/workspace.rs), [mcp_access](../../src/mcp_access.rs) | [workspace](../../tests/workspace.rs), [MCP](../../tests/mcp.rs) | Ca đường dẫn thoát, liên kết, tệp không đọc được và quyền cấp theo repo. Kho dữ liệu nội bộ và phần ghi Git đã được duyệt có ranh giới riêng trong [An toàn](security.md). |
| Model chạy loopback (REQ-001, REQ-015) | [runtime](../../src/runtime.rs) | [CLI](../../tests/cli.rs), [phép kiểm kiến trúc](../../tests/docs.rs) | CLI từ chối địa chỉ model ngoài loopback. Kiểm kiến trúc rà lối dùng trực tiếp thư viện HTTP và socket TCP, UDP trong lõi. Ngoại lệ người dùng đã duyệt là agent đám mây, kiểm bản mới, đọc PR/CI và đo internet khi người dùng bật, theo ADR-0014, ADR-0018, ADR-0027 và ADR-0032. |
| Lõi chạy chương trình qua một chỗ, Desk chỉ ghi Git khi người dùng bấm (REQ-049, ADR-0026, ADR-0027) | [process](../../src/process.rs), [git_actions](../../desk/src/git_actions.rs) | [phép kiểm kiến trúc](../../tests/docs.rs), [IPC](../../desk/tests/ipc.rs), [Git write](../../tests/git_write.rs) | Rà mọi kiểu nhập và gọi `Command` để chạy chương trình trong lõi, kể cả nhập gộp và đổi tên. Mã của Desk, terminal và cầu Web rà theo [danh sách](#chương-trình-và-socket-ngoài-lõi) bên dưới. Rà nguồn theo dạng khai báo, có thể bỏ sót bí danh và cách nhập bắc cầu. Desk, Session Host và Web có vòng đời riêng theo ADR-0028 và ADR-0030. IPC kiểm quyền cửa sổ và các bước xác nhận bắt buộc. Giao diện quyết định khi nào gửi lệnh. |
| Nội dung bị loại được đếm hoặc nêu, luật critical không bị cắt, nội dung repo là dữ liệu (REQ-013, REQ-014, REQ-015) | [workspace](../../src/workspace.rs), [context](../../src/context.rs) | [context](../../tests/context.rs), [CLI](../../tests/cli.rs), [ask](../../tests/ask.rs) | Kiểm đầu ra, giới hạn và lỗi khi thiếu chỗ. Phản ứng của model thật với dữ liệu đưa vào cần số đo và đánh giá riêng. |
| Lõi dùng được khi thiếu FLOW Harness (REQ-013) | [harness](../../src/harness.rs) | [harness](../../tests/harness.rs) | Thử repo chưa khởi tạo và tìm độc lập, phân biệt thiếu cấu hình với lỗi. |
| Trạng thái dùng chung có chủ, lớp phụ thuộc một chiều | [bảng trạng thái](state.md), bảng tầng ở trên | [phép kiểm kiến trúc](../../tests/docs.rs) | Kiểm kiểu đồng bộ hóa đã liệt kê, vòng phụ thuộc và chiều lớp. Quyền sở hữu qua lần nối lại được kiểm ở [Session Host](../../terminal/tests/host.rs). |
| Lõi và terminal độc lập với Desk, Desk phát hành không kéo cầu Web (REQ-006, REQ-053, ADR-0030) | Cargo workspace | [phép kiểm kiến trúc](../../tests/docs.rs) | Đọc metadata Cargo để đối chiếu phụ thuộc. Nghiệm thu gói chạy thật có bằng chứng riêng ở [Số đo](measurements.md). |
| IPC khớp đăng ký, kiểu và phạm vi cửa sổ (REQ-023, REQ-053, ADR-0014, ADR-0030) | [commands](../../desk/src/commands.rs), [bộ phân phối](../../desk/src/lib.rs), [manifest](../../desk/build.rs), [kiểu trang](../../ui/src/core.ts), [cầu Web](../../web/src/page.rs) | [phép kiểm kiến trúc](../../tests/docs.rs), typecheck UI, [IPC native](../../desk/tests/ipc.rs), [điều phối Web](../../web/tests/page.rs), [truyền tải Web](../../web/tests/server.rs) | Tên lệnh khai báo, đăng ký và khai kiểu phải khớp. Cấu hình chỉ kích hoạt hai capability đã chốt, mỗi capability giới hạn ở cửa sổ cục bộ của nó. Rust và TypeScript kiểm kiểu trong từng phía, test IPC kiểm các yêu cầu và kết quả được thực thi. Cầu Web dùng cùng bộ phân phối và capability của cửa sổ chính. |

Cửa sổ [main](../../desk/capabilities/main.json) được gọi `resources`, `resource_apps`, `resource_device`, `read_connection` và `hide_secrets`; `fit_resources` và `close_resources` chỉ thuộc cửa sổ [resources](../../desk/capabilities/resources.json). Các lệnh tài nguyên chỉ đăng ký trên macOS. Dev Web chuyển `choose_folder` và `choose_worktree_directory` đến hộp thoại native. Các trường hợp xin quyền, vòng đời khi hệ điều hành ngủ và thao tác trong gói phát hành cần bằng chứng thực tế riêng. Kiểm tên lệnh và rà cách nhập thư viện bổ sung cho kiểm hành vi đang chạy.

### Chương trình và socket ngoài lõi

Ngoài lõi, chỉ các tệp dưới đây được chạy chương trình hoặc mở socket. [Phép kiểm kiến trúc](../../tests/docs.rs) đỏ và nêu tên tệp khi danh sách này lệch với mã. Rà theo dạng viết trong mã nguồn, nên vẫn có thể sót bí danh kiểu và cách nhập bắc cầu.

| Tệp | Chạy gì hoặc mở gì | Quyết định | Giới hạn |
|---|---|---|---|
| [desk/src/agent_launch.rs](../../desk/src/agent_launch.rs) | Dựng lệnh cho CLI agent người dùng đã lưu, để `model_catalog` chạy | ADR-0014 | Không đặt ở đây; `model_catalog` đặt 8 giây, 64 KiB |
| [desk/src/agent_version.rs](../../desk/src/agent_version.rs) | CLI agent người dùng đã lưu, với `--version` | ADR-0014 | 3 giây, 4 KiB, qua `probe` đã kiểm ở [lượt dò](../../desk/tests/model_catalog.rs) |
| [desk/src/codex_stdio.rs](../../desk/src/codex_stdio.rs) | Codex do người dùng mở, `app-server` | ADR-0014 | Không đặt hạn: sống theo phiên người dùng mở. Đầu ra lỗi giữ 4 KiB cuối |
| [desk/src/git_actions.rs](../../desk/src/git_actions.rs) | `/usr/bin/open` để mở PR hoặc hiện tệp khi người dùng bấm | ADR-0026, ADR-0027 | 10 giây, kiểm ở [process](../../tests/process.rs) |
| [desk/src/mcp_check.rs](../../desk/src/mcp_check.rs) | Server MCP người dùng thêm, hoặc `/usr/bin/curl` tới địa chỉ của server đó | ADR-0016 | 30 giây cho lệnh, 10 giây cho địa chỉ, 256 KiB, kiểm ở [server MCP](../../desk/tests/mcp_servers.rs) |
| [desk/src/model_catalog.rs](../../desk/src/model_catalog.rs) | CLI agent người dùng đã lưu, để đọc danh sách model | ADR-0014 | 8 giây, 64 KiB, kiểm ở [lượt dò](../../desk/tests/model_catalog.rs) |
| [desk/src/probe.rs](../../desk/src/probe.rs) | Chạy lệnh do `agent_version`, `mcp_check`, `model_catalog` và `updates` dựng | ADR-0014, ADR-0016, ADR-0018 | Thời gian (giây) và số byte do bên gọi đặt, dừng cả nhóm tiến trình khi quá hạn, kiểm ở [lượt dò](../../desk/tests/model_catalog.rs) |
| [desk/src/session_host.rs](../../desk/src/session_host.rs) | Chính chương trình Desk, làm tiến trình giữ phiên và tiến trình canh | ADR-0028 | Không đặt hạn: phải sống lâu hơn cửa sổ Desk |
| [desk/src/session_host/app.rs](../../desk/src/session_host/app.rs) | `/bin/launchctl`, `/usr/bin/codesign` và công cụ hệ thống để dựng bản giữ phiên | ADR-0028 | 20 giây, kiểm ở [process](../../tests/process.rs). Riêng lệnh gỡ việc lúc thoát không chờ kết quả |
| [desk/src/session_impact/channel.rs](../../desk/src/session_impact/channel.rs) | Unix socket của phiên agent | ADR-0029 | Chỉ nhận tiến trình cùng người dùng, kiểm ở [tests](../../desk/src/session_impact/tests.rs) |
| [desk/src/session_impact/claude.rs](../../desk/src/session_impact/claude.rs) | Unix socket của phiên agent | ADR-0029 | Hạn đọc và ghi, kiểm ở [tests](../../desk/src/session_impact/tests.rs) |
| [desk/src/terminals.rs](../../desk/src/terminals.rs) | Nhận lệnh tiến trình canh từ `session_host` | ADR-0028 | Không đặt hạn: không tự chọn chương trình |
| [desk/src/updates.rs](../../desk/src/updates.rs) | `/usr/bin/curl` tới một địa chỉ GitHub cố định, `/usr/bin/open` để mở bản phát hành | ADR-0018 | 10 giây, 64 KiB, kiểm ở [updates](../../desk/tests/updates.rs) |
| [terminal/src/client.rs](../../terminal/src/client.rs) | Unix socket của tiến trình giữ phiên | ADR-0028 | Chỉ nhận tiến trình cùng người dùng, kiểm ở [Session Host](../../terminal/tests/host.rs) |
| [terminal/src/guard.rs](../../terminal/src/guard.rs) | Tiến trình canh do bên gọi dựng | ADR-0028 | Không đặt hạn: phải sống tới khi tiến trình giữ phiên mất |
| [terminal/src/host.rs](../../terminal/src/host.rs) | Unix socket của tiến trình giữ phiên | ADR-0028 | Chỉ nhận tiến trình cùng người dùng, kiểm ở [Session Host](../../terminal/tests/host.rs) |
| [terminal/src/launch.rs](../../terminal/src/launch.rs) | Tiến trình giữ phiên do bên gọi dựng | ADR-0028 | Không đặt hạn: phải sống lâu hơn cửa sổ Desk |
| [terminal/src/lib.rs](../../terminal/src/lib.rs) | Shell hoặc agent người dùng mở trong PTY | ADR-0014 | Không đặt hạn: người dùng dừng. Đầu ra giữ trong bộ đệm có giới hạn, kiểm ở [terminal](../../terminal/tests/terminal.rs) |
| [terminal/src/process_tree.rs](../../terminal/src/process_tree.rs) | `/bin/ps` với đối số cố định | ADR-0028 | Không đặt hạn: `ps` của hệ điều hành đọc bảng tiến trình rồi thoát. Đầu ra không có trần; đây là chỗ còn hở nếu `ps` treo |
| [terminal/src/wire.rs](../../terminal/src/wire.rs) | Đọc và ghi khung trên Unix socket | ADR-0028 | Cỡ khung có giới hạn, kiểm ở [Session Host](../../terminal/tests/host.rs) |
| [web/src/main.rs](../../web/src/main.rs) | Cổng TCP trên loopback, chỉ trong bản web khi phát triển | ADR-0030 | Chỉ nghe `127.0.0.1`, kiểm ở [server](../../web/tests/server.rs) |
| [web/src/server.rs](../../web/src/server.rs) | Kết nối TCP của trang trên loopback | ADR-0030 | Giới hạn số kết nối và thời gian ghi, kiểm ở [server](../../web/tests/server.rs) |

## Quyết định

Lý do của từng lựa chọn nằm ở [sổ quyết định](../decisions/README.md).

## Thêm một phần mới

1. Có REQ `agreed` và thuộc mốc hiện tại.
2. Phần đọc tệp đi qua `workspace`, gọi model đi qua `runtime`, chạy chương trình đi qua `process`. Không mở đường thứ hai.
3. Khả năng nằm trong `src/`. CLI chỉ đọc tham số và in kết quả; Desk chỉ nhận lệnh IPC và gọi lõi.
4. Hành vi có test trong `tests/`, đặt theo điều người dùng thấy.

## Tích hợp FLOW Harness

- Chỉ nhận phiên bản chính 1. Định dạng lạ là lỗi, không coi là "không có luật".
- Harness trả mã thoát 0 cả khi repo chưa khởi tạo, nên FLOW tự kiểm tra trước khi gọi.
- Lệnh lấy tóm tắt của Harness có cập nhật trạng thái cục bộ của nó khi có ghi nhớ khớp, tức không thuần đọc.
- Tóm tắt chỉ chứa ý chính và đường dẫn. Bước sau cần đọc toàn văn luật critical.

## Giới hạn đã biết

- Số token là ước lượng theo byte, chưa dùng tokenizer của model. Số thật có thể cao hơn ngân sách khoảng 12%.
- Ranh giới khai báo dựa vào biểu thức chính quy và mức thụt dòng. Chuỗi nhiều dòng sát lề hoặc mã thụt dòng lệch có thể ngắt sớm một hàm. Tên trong nhóm `const (` của Go và hàm lồng trong hàm chưa được nhận riêng.
- Bộ lọc bí mật dựa trên mẫu.
- Tìm kiếm, tab tệp và ngữ cảnh cho agent không đọc tệp ẩn, kể cả cấu hình CI trong `.github`. Chúng được đếm là `hidden`. Desk chỉ đọc diff của tệp này khi người dùng mở.
- Tệp bị `.gitignore` loại và liên kết tượng trưng không được đọc và chưa được đếm.
- `bench` không nhận ra chương trình khác đang dùng GPU, nên số đo có thể thấp hơn thực tế.

### Bộ đo tài nguyên macOS

REQ-034 chạy trong tiến trình Desk, một bộ lấy mẫu dùng chung cho thanh menu, bảng và dải đo trong cửa sổ chính.

- `monitor` lấy mẫu mỗi hai giây, mỗi giây khi bảng thanh menu mở và gộp hai mẫu thành một điểm lịch sử, giữ đủ hai phút trong RAM. Ba khoảng dài giữ trung bình 10 giây, 30 giây và 5 phút, cũng chỉ trong RAM, không ghi ra tệp. `systemstat` đọc CPU và bộ nhớ, `sysinfo` đọc mạng; cả hai là API Rust an toàn nên phần này không cần `unsafe`. Áp lực bộ nhớ đọc bằng `sysctl`, ở mỗi mẫu khi bảng mở và mỗi mười giây khi đóng.
- GPU và ổ đĩa đọc bằng `ioreg`, không cần quyền quản trị. Mỗi lần là một tiến trình con, nên nhịp đọc theo việc có ai đang xem: trang vừa hỏi số đo trong sáu giây thì mỗi loại bốn giây một lần, không thì mười giây một lần. Mười giây bằng một điểm của khoảng 15 phút, nên các khoảng dài vẫn đủ điểm. Trang ngừng hỏi khi bị che và hỏi lại ngay khi hiện ra.
- Bốn mục trên thanh menu vẽ thẳng ra ảnh ít nhất hai điểm ảnh mỗi điểm; độ rộng chỉ đặt lại khi đổi.
- `device` chỉ chạy khi bảng hoặc thẻ mở, năm giây một lần và chỉ đọc phần của mục đang xem. Nhiệt độ CPU lấy cảm biến nóng nhất của chip qua `sysinfo`. Ổ đĩa đọc bằng `diskutil` và `ioreg`. Kết nối đọc bằng `route`, `ifconfig`, `networksetup` và bộ đếm của `sysinfo`. Không lệnh nào gửi gói tin ra ngoài máy hay cần quyền quản trị.
- Xung nhịp chưa có vì cần `unsafe` hoặc quyền quản trị.
- Biểu đồ tự vẽ bằng SVG và trôi bằng `motion/mini` có sẵn. Không dùng thư viện biểu đồ vì phải giữ thang cố định và để đứt chỗ thiếu mẫu.
- Phép đo mạng cộng các giao diện `en*`. Tập giao diện đổi hoặc bộ đếm giảm thì đợi mẫu kế tiếp.
- `agent_usage` phục vụ Tổng quan qua `read_agent_usage` và `set_usage_source`. Desk tuần tự hoá hai lệnh ngoài luồng giao diện. Mỗi lần đọc kiểm tra lại danh sách tệp và vùng được phép. Bộ nhớ đệm theo thiết bị, inode, kích thước và thời điểm sửa chỉ chứa sự kiện đã tách. Tệp không đổi trong 60 ngày không được mở. Khi tệp thay đổi, đọc lại toàn tệp trong trần 512 MB.
- Với Claude, gộp giá trị lớn nhất từng bộ đếm theo mã phản hồi và yêu cầu, dùng UUID khi thiếu mã phản hồi. Với Codex, tính từ `last_token_usage`, dùng mã lượt và mốc tổng để đối chiếu bản lặp cùng bộ đếm, dự phòng theo thời điểm và bộ đếm. Không cộng tổng tích luỹ hay cộng suy nghĩ lần nữa. Tổng hợp theo ô 15 phút, phiên, model và worktree. Ảnh hạn mức mới nhất của mỗi cửa sổ giữ thời gian ghi để giao diện nhận ra ảnh cũ hoặc hết hạn.
- `app_usage` chỉ chạy khi bảng mở, năm giây một lần: `ps` cho CPU, `top` cho RAM, `libproc` cho ổ đĩa, `nettop` cho mạng ngoài máy. `libproc` chỉ đọc được tiến trình của người dùng, số còn lại được đếm và hiện. Các mục khác dùng công cụ của hệ điều hành vì chúng đọc được cả tiến trình của hệ thống. RAM lấy từ `top` vì RSS bỏ sót phần đã nén.
- Bảng là một cửa sổ webview riêng, tạo khi mở và huỷ khi đóng. Cửa sổ này không gọi được lệnh đọc mã. Desk đưa nền và chuyển động đã chọn vào địa chỉ của bảng, nên bảng cũng không cần quyền đọc cài đặt.
- Đóng cửa sổ chính thì Desk ở lại thanh menu. "Thoát FLOW", `⌘Q` hoặc thoát từ Dock thì Desk dừng hẳn. Terminal và agent chạy tiếp trong cả hai trường hợp, theo [ADR-0028](../decisions/ADR-0028-session-host.md).

## Đối chứng thay đổi theo phiên

Thư viện Rust `flow_desk::impact` nhận sự kiện do bộ điều phối cung cấp. Chưa có luồng gửi sự kiện trực tiếp từ PTY, hook hoặc giao diện vào thư viện này. Phép ước đoán theo giờ sửa của REQ-032 vẫn giữ nguyên.

- Bộ điều phối chịu trách nhiệm xác nhận danh tính phiên, lượt, thao tác, gốc worktree được phép, vòng đời cây, thứ tự phiên bản và hai bản nội dung được quan sát độc lập. Một phiên có thể gửi nhiều thao tác tới nhiều cây. Khi hai phiên cùng sửa một tệp, nơi gọi phải xếp thứ tự theo lần ghi của tệp, không theo thứ tự kết thúc cuộc trò chuyện.
- `record_codex_batch` nhận `item/completed` dạng `fileChange` thành công của Codex App Server. Mã luồng, lượt và thao tác phải khớp với giá trị mong đợi. Tất cả cập nhật trong cùng sự kiện phải cùng cây và khớp trước khi ghi nhận. Phát lại báo lỗi. Adapter khác có thể gọi `record` cho một thay đổi đã chuẩn hóa và xác nhận thành công, với mã ổn định cho mỗi lần phát lại.
- Patch văn bản phải có số dòng, ngữ cảnh và nội dung trùng với hai bản. Các khoảng không sửa cũng phải khớp. Chỉ nhận cập nhật tệp văn bản UTF-8 dùng LF có xuống dòng cuối hoặc nội dung rỗng. Chưa hỗ trợ tạo, xóa, đổi tên tệp, patch bị cắt, thay đổi nhị phân hoặc lệnh shell thiếu patch. Trả lỗi khi khối thay thế chứa lại dòng vừa xóa, thay vì đoán tác giả.
- `history` lọc trước khi trả từng lần sửa theo phiên, lượt, cây hoặc nhóm phiên của một nhiệm vụ, kể cả phiên con được bên gọi xác nhận. Phạm vi cây chỉ gồm sự kiện có bằng chứng. Diff Git toàn cây vẫn do lõi cung cấp. `current` so nội dung hiện tại với phiên bản mới nhất rồi trả số dòng thêm trên bản hiện tại và số dòng bị bỏ trên bản đầu. Khi thay thế, ghép theo vị trí trong khối. Dòng về mốc cũ được loại khỏi phần còn hiệu lực khi nhận diện được. Không dùng kết quả này để tự áp patch hoặc cấp quyền duyệt. Các lần di chuyển hay lặp lại dòng có thể có nhiều cách ghép.
- Gặp sai phiên bản hoặc nội dung phải đối chiếu lại đầu vào. Nếu mất sự kiện, mất nguồn hoặc cây bị xóa, bên gọi phải dùng `interrupt` ngay. Khi đó chỉ đọc được lịch sử, kể cả cây mới cùng đường dẫn phải có định danh mới và mốc riêng. Nếu đã ngắt 2.048 cây, cần tạo nhật ký mới. Không suy ra rằng không có thay đổi từ danh sách trống hoặc từ lỗi thiếu bằng chứng.

Kiểm tra bằng `cargo test --locked -p flow-desk --test impact`. Chạy riêng `cargo test --locked -p flow-desk --test impact -- --ignored --nocapture` để đo P95 ghi và truy vấn trên tệp hai dòng với 1.000 thay đổi lần lượt từ hai phiên. Phép đo chỉ bao gồm xử lý Rust trong bộ nhớ.

### Nhận thông báo Codex App Server

`live_impact::LiveImpact` nhận từng thông báo đã tách khỏi phản hồi RPC theo thứ tự trên một kết nối. Bộ điều phối đăng ký trước mã phiên, mã hội thoại, cây và nội dung từng tệp. Một phiên có thể theo dõi nhiều cây. Hai phiên sửa lần lượt cùng một tệp dùng chung chuỗi phiên bản. Khi nhận `turn/started`, thư viện mở lượt cho đúng hội thoại. Giữa `item/started` và `item/completed`, mã thao tác, tập đích và patch của `fileChange` phải khớp. Khi hoàn tất, bên gọi cung cấp nội dung thực tế qua hàm đọc. Nhật ký chỉ nhận cả lô sau khi kiểm tra từng tệp.

Nếu hai thao tác cùng mở trên một đích hoặc có lỗi xác minh, toàn bộ luồng dừng xác nhận hiện trạng. Lịch sử đã ghi vẫn tra được. Gọi `interrupt` khi mất kết nối và tạo luồng mới với mốc mới để tiếp tục. API Rust `receive_event` chỉ nhận nội dung hỗ trợ cập nhật tệp đã đăng ký. Cầu nối stdio còn kiểm tra sự tồn tại của tệp. Lệnh shell không phát `fileChange` không cung cấp bằng chứng tác giả. Desk vẫn chạy phiên tương tác qua PTY. Thử bằng `cargo test --locked -p flow-desk --test live_impact`.

### Thao tác sửa tệp của công cụ

`LiveImpact::receive_tool_edit` nhận hai mốc của cùng một `ToolEdit`. Bên gọi phải mở lượt đã gắn đúng hội thoại và khai báo đường dẫn trước. `bind_snapshot` phân biệt tệp chưa tồn tại với tệp trống. Khi bắt đầu, lõi tính nội dung dự kiến và giữ bản vá trong RAM. Khi kết thúc, lõi đối chiếu loại thao tác, đầu vào, mã gọi và đường dẫn trước khi yêu cầu đọc tệp thực tế. Chỉ ghi nhật ký khi toàn bộ bản vá khớp. Dòng giữ nguyên giữa hai đoạn sửa vẫn giữ tác giả cũ. Trường hợp chèn hoặc xóa dòng trùng không xác định được vị trí thì từ chối xác minh.

`receive_claude_edit` chuyển dữ liệu theo [hợp đồng hook Claude Code](https://code.claude.com/docs/en/hooks) cho `Edit` và `Write`. Bên gọi truyền riêng mã hội thoại mong đợi và mã lượt. Ví dụ thử trong `desk/tests/live_impact.rs` ghép một lần thay chuỗi với một bản vá Codex trên cùng tệp. Với Claude PTY có hook, Desk lấy mốc trước khi sửa, dùng `tool_use_id` ghép hai sự kiện cùng phiên và đối chiếu bản trên đĩa sau khi sửa. Các lần gọi chồng thời gian nằm chung một lượt trong nhật ký, tối đa 64 lần đang mở, nên sửa song song nhiều tệp không mất tệp nào. Lần gọi mới trên cùng tệp thay lần dở của chính phiên đó. Khi Claude hết lượt hoặc nhận yêu cầu mới, Desk bỏ mọi thao tác dở để một lần sửa bị từ chối quyền không khoá tệp với phiên khác. Mọi hội thoại chạy trong cùng PTY, kể cả agent con và hội thoại mở sau `/clear`, được ghi cho phiên Desk đó. Lần sửa đã chạy mà không ghi nhận được thì được đếm, nêu tệp và lý do.

Claude chỉ gửi sự kiện kết thúc khi công cụ thành công, nên Desk ghi đúng nội dung công cụ đã tạo ra, rồi so với bản trên đĩa. Phần lệch do lệnh shell, công cụ định dạng hoặc người sửa được ghi là thay đổi bên ngoài, không thuộc phiên nào. Trước mỗi lần sửa mới, Desk cũng so như vậy. Phép so tìm dãy dòng chung dài nhất, dòng còn nguyên giữ tác giả cũ. Dòng trùng nội dung có thể ghép với nhiều vị trí. Đoạn đổi lớn hơn 4 triệu ô so sánh được tính là thay cả khối. Desk chỉ đặt lại nhật ký chung khi lõi từ chối ghi, ví dụ vượt giới hạn, và báo cho mọi phiên trong cây. Bài kiểm hồi quy dùng PTY và chương trình hook Desk thật với CLI giả lập tự tách phiên tiến trình.

### Phiên Codex có cấu trúc

Khi tạo phiên, chọn Codex không có đối số tùy chỉnh rồi bật Codex App Server. Sau xác nhận, terminal của Desk chạy cầu nối trong sandbox. Cầu nối mở chương trình Codex đã chọn qua stdin và stdout, tạo hội thoại trong thư mục phiên, gửi mỗi dòng yêu cầu thành một lượt. Dùng `:quit` để thoát. Khi tắt công tắc hoặc tiếp tục lịch sử, Desk dùng đường PTY cũ.

Desk tự lấy mốc khi nhận `item/started` của thao tác `fileChange`. Khi chưa có tệp, cầu nối giữ mã hội thoại và mã lượt từ `turn/started`, rồi đăng ký mốc và chuyển sự kiện mở lượt vào nhật ký trước bản vá đầu tiên. Lượt chỉ trò chuyện không cần lấy mốc.

Codex 0.180.0 báo `item/started` và ghi tệp trong cùng một mili giây, nên lúc Desk đọc thì tệp có thể đã ở bản sau khi sửa. Desk đối chiếu tệp với từng đoạn của bản vá theo số dòng và ngữ cảnh. Tệp khớp bản trước thì lấy làm mốc. Tệp khớp bản sau thì Desk đảo bản vá để có mốc. Không khớp bản nào thì từ chối. Lúc `item/completed`, toàn tệp vẫn phải khớp mốc cộng bản vá, nên mốc chọn sai chỉ làm Desk dừng theo dõi chứ không gán nhầm dòng. Tệp đã bị xóa lấy mốc từ nội dung Codex báo trong thao tác xóa. Tệp mới đã có trên đĩa chỉ được nhận khi giờ tạo không sớm hơn `startedAtMs`, nên tệp có từ trước bị ghi đè không bị coi là tạo mới. Khác biệt do người hoặc lệnh shell sửa giữa hai lần Codex ghi được tính là thay đổi bên ngoài, tác giả của các dòng còn nguyên được giữ.

Có thể gõ `:track src/lib.rs` để lấy mốc sớm trước khi yêu cầu sửa. Sau lượt sửa, gõ `:diff src/lib.rs` để xem số dòng hiện còn hiệu lực và lịch sử các lần sửa đã xác minh. Các phiên stdio trong cùng thư mục khởi chạy dùng chung nhật ký trong RAM của Desk. Mỗi phiên chỉ xem thao tác của mình. Desk theo đích chuyển đã xác minh nếu phiên còn dòng ở đó. Thao tác ghi bằng shell không có patch được xác minh. Khi nội dung thực tế lệch mốc, `:diff` từ chối kết quả, còn bảng Theo phiên giữ tác giả của các dòng còn nguyên và đếm phần lệch là thay đổi bên ngoài. Nếu không xác minh được bản vá, Desk báo lỗi và dừng theo dõi phần còn lại của lượt. Bảng thay đổi của worktree theo REQ-032 chỉ ước đoán cho tệp chưa xác minh hết.

### Nhật ký chung cho nhiều phiên

Hai cầu nối do cùng một Desk mở trong một thư mục thực dùng chung chuỗi phiên bản. Ví dụ, hai phiên lần lượt sửa hai dòng khác nhau trong `settings.txt`. Gõ `:diff settings.txt` ở mỗi phiên để xem các dòng hiện còn hiệu lực và lịch sử riêng. Nếu phiên sau sửa đè dòng của phiên trước, dòng đó rời danh sách hiện tại của phiên trước nhưng vẫn có trong lịch sử. Không khẳng định tác giả trong khi có thao tác đang ghi vào đích.

Nhánh đã vào nhánh nhận qua squash hoặc cherry-pick không để lại commit chung. `landed_commits` đọc tối đa 200 commit gần nhất của nhánh nhận kể từ điểm rẽ và 50 commit gần nhất của nhánh nguồn. Một commit được coi là cherry-pick khi cùng tác giả, cùng giờ viết và cùng bản vá với một commit của nhánh. Nó được coi là squash khi không cũ hơn commit cuối của đoạn nhánh, có tên hoặc email của một tác giả trên đoạn đó và có bản vá giống hệt cả đoạn. So bản vá gồm cả dòng ngữ cảnh và khoảng trắng, chỉ bỏ số dòng và mã blob của tệp văn bản. Chỉ dòng mà commit đó thêm hoặc bỏ mới được gán; phần còn lại để là chưa rõ tác giả.

Mốc "từ lúc bắt đầu" tính theo nhánh đang đứng: nhánh có sẵn dùng commit của chính nó lúc phiên bắt đầu, nhánh tạo sau dùng merge-base với điểm xuất phát. Vì vậy commit cũ của một nhánh và tệp Git thay khi đổi nhánh không bị tính cho agent. Phần gán theo giờ sửa cũng nhớ riêng theo nhánh, nên quay lại nhánh cũ không đổi phiên đã nhận tệp.

Mỗi cây giữ một nhật ký cho từng nhánh. Desk đọc tên nhánh từ `HEAD` trước mỗi lần ghi nhận và mỗi lần đọc bảng. Sang nhánh chưa gặp thì nhật ký được chép sang nhánh đó, nên thay đổi chưa commit đi theo vẫn đúng tác giả. Quay lại nhánh cũ thì dùng lại nhật ký đã cất. Ở nhánh mới, tệp không còn dòng nào của các phiên được lấy mốc lại khi sửa lần đầu, nên khác biệt sẵn có giữa hai nhánh không bị tính là thay đổi bên ngoài. `HEAD` tách rời, ví dụ khi rebase, dùng tiếp nhật ký của nhánh trước. Dữ liệu ở nhánh không được checkout được đối chiếu với commit mới nhất của nhánh đó, chỉ trả các dòng còn trong commit. Nhánh đã xoá chỉ còn tên. Cất tối đa 16 nhánh, bỏ nhánh rời lâu nhất trước và đếm số đã bỏ. Dòng đang nằm trong stash không thuộc nhánh nào nên không hiện cho tới khi lấy ra. Git đổi tệp trước khi đổi `HEAD`, vì vậy một lần sửa rơi đúng khoảng đó có thể bị ghi vào nhánh cũ.

Khi phát hiện thao tác chồng lấn, sai patch hoặc mất kết nối giữa lần sửa, Desk bỏ mốc và lịch sử của nhóm thư mục đó. Lượt mới có thể lấy lại mốc tự động. Lệnh `:track` vẫn cho phép lấy mốc thủ công trước lượt. Phiên khác thư mục có nhật ký riêng. Nhật ký của một phiên còn xem được sau khi tiến trình thoát và mất khi đóng phiên. Đóng phiên cuối cùng giải phóng nhật ký của cây. Trong bảng Thay đổi, mọi phiên thuộc cây Git mặc định mở Theo phiên. Phiên không có kênh báo sửa tệp chỉ có tệp ước đoán theo giờ sửa. Dòng xóa đánh số theo bản mốc, dòng thêm theo bản hiện tại. Bảng đọc lại sau mỗi ba giây khi hiển thị và bỏ phản hồi của tab cũ. Chọn Cả cây để xem Git như trước. Thư mục không có Git vẫn dùng bảng cũ.

Từ tab X có thể chọn xem cùng tối đa ba phiên khác trong cùng kho, kể cả ở Y và Z. Lựa chọn riêng cho từng tab. Mỗi nhóm giữ mã phiên và nhánh của chính nó. Việc xem cùng không cấp quyền ghi chéo cây hay gán thay đổi của Y, Z cho X.

Trong Theo phiên, danh sách tệp mở trước. Bấm tên tệp để xem chi tiết, Escape để đóng. Ưu tiên trạng thái A, D, M, R đã xác minh trong nhật ký. Khi thiếu trạng thái của phiên, dùng trạng thái của Git nếu có. Tệp chỉ thấy qua Git lấy từ danh sách Desk ước lượng theo giờ sửa, số dòng đọc từ diff kể từ lúc bắt đầu. Cây có hơn một phiên, hoặc phiên không có nhật ký, thì tệp chỉ thấy qua Git nằm ở nhóm riêng Theo giờ sửa, có vòng nét đứt và tổng riêng; tổng của nhánh chỉ gồm phần đã xác minh. Phiên có nhật ký trong cây một phiên không tách nhóm, chi tiết tệp ghi rằng số dòng có thể gồm phần sửa tay. Tệp đã xác minh nhưng còn dòng đổi bên ngoài cũng mang dấu này, tooltip nêu số dòng, và các dòng đó không cộng vào tổng. Tệp có phiên khác cùng sửa hiện biểu tượng agent kèm số, bấm để chuyển sang phiên đó. Một lượt đọc trả tối đa 200 tệp. Phần nội dung vượt 256 KiB hoặc 2.048 dòng bị bỏ nhưng vẫn có số dòng. Thiếu số dòng của một tệp thì tệp đó và tổng hiện dấu gạch kèm lý do, không cộng dở.

Trong cùng bảng Theo phiên, các yêu cầu Git từ mốc đầu cùng cây, cùng phiên bản và cùng lượt làm mới dùng chung một lần đọc đang chạy. Desk bỏ tham chiếu dùng chung khi hoàn tất hoặc lỗi. Mỗi phiên vẫn đọc nhật ký riêng. Nếu phiên bản cây thay đổi khi chi tiết Git đang mở, bảng đọc lại và bỏ kết quả cũ đến muộn.

Adapter chuyển dữ liệu thành `EditEvent` trước khi lõi đối chiếu. Hai nguồn thực đang nối là Codex App Server và Claude Code qua hook. Nguồn Rust trực tiếp dùng trong kiểm thử. Mỗi luồng phải gắn với một phiên duy nhất. Mỗi lượt phải có đầu và cuối, nội dung patch của cùng thao tác phải khớp ở cả hai mốc. Lõi kiểm tra đường dẫn đã đăng ký, giới hạn kích thước và bản tệp sau sửa trước khi ghi cả lô. Khi thiếu bằng chứng, luồng dừng xác minh. Khi tạo hoặc chuyển tệp mà chưa có mốc, Desk phải thấy đích chưa tồn tại lúc bắt đầu, hoặc thấy giờ tạo của đích không sớm hơn lúc Codex bắt đầu thao tác. Đích đã đăng ký trước vẫn dùng mốc đã lưu. Tạo và xóa cần khớp toàn bộ nội dung cùng trạng thái tồn tại. Khi chuyển, Desk đối chiếu phần sửa giữa nguồn và đích, ghi hai đường dẫn trong nhật ký và chỉ tính các dòng thay đổi. Dòng giữ nguyên không được gán cho phiên chuyển tệp. Dòng còn nguyên giữ tác giả qua các lần chuyển theo vị trí trong bản vá, kể cả khi có dòng trùng nội dung. Lịch sử thao tác và dòng xóa trên bản mốc vẫn gắn với đường dẫn cũ.

Ví dụ, phiên 1 sửa dòng đầu của `settings.txt`. Phiên 2 chuyển tệp sang `moved.txt` và sửa dòng thứ hai. Cả hai phiên dùng mốc tự động. Sau khi chuyển, `:diff moved.txt` và bảng Theo phiên trả dòng 1 cho phiên 1, dòng 2 cho phiên 2. Phiên 1 thấy nhãn M trên đích vì còn dòng của mình và có thể sửa tiếp ngay cả khi chưa mở diff. Chỉ phiên 2 có thao tác đổi tên trong lịch sử. Nếu dòng 1 bị ghi đè, phiên 1 mất dòng này ở đích nhưng vẫn tra được thao tác gốc bằng `:diff settings.txt`.

Danh sách theo phiên giữ loại thao tác của phiên ngay cả khi Git đã sạch. Chuyển tệp hiện nguồn bị xóa và đích đổi tên. Thao tác sửa tiếp theo trong cùng phiên giữ nhãn tạo hoặc đổi tên. Trạng thái Git toàn cây được tính độc lập.
