# Trạng thái

Tệp này ghi mỗi trạng thái của FLOW do tệp mã nào giữ, nằm ở đâu và khi nào mất. Module khác chỉ đọc hoặc đổi qua hàm của tệp giữ nó. CLI không giữ trạng thái giữa hai lần chạy, trừ các tệp trên đĩa ở cuối trang.

`tests/docs.rs` tìm mọi tệp có khoá, biến nguyên tử hoặc ô khởi tạo một lần và báo khi tệp đó chưa có trong bảng.

## Trong bộ nhớ của Desk

Desk thoát thì mất hết phần này. Cột cuối ghi lúc mất sớm hơn. Mở lại Desk thì danh sách phiên, điểm xuất phát và tab terminal dựng lại từ hồ sơ mà tiến trình giữ phiên còn giữ.

### Thư mục, Git và nhánh

| Tệp | Giữ gì | Mất hoặc đổi khi |
|---|---|---|
| `desk/src/folder.rs` | Thư mục đang mở | Người dùng chọn thư mục khác |
| `desk/src/git_turns.rs` | Tệp, việc gửi nhận của từng cây và danh sách stash đang có lượt ghi, kèm tên lệnh | Lượt ghi kết thúc |
| `desk/src/git_actions.rs` | 20 lần bỏ thay đổi gần nhất để hoàn tác, lượt soạn commit đang chạy | Lần bỏ thứ 21 đẩy lần cũ nhất ra; lượt soạn mới dừng lượt cũ |
| `desk/src/branches.rs` | Điểm xuất phát, trạng thái nhánh và tệp đã đổi của từng cây có agent | Đóng phiên cuối cùng của cây |
| `src/process.rs` | Kết quả kiểm bản Git và cấu hình driver đã đọc của từng repo | Tệp cấu hình Git đổi thì đọc lại |

### Agent

| Tệp | Giữ gì | Mất hoặc đổi khi |
|---|---|---|
| `desk/src/agents/supervisor.rs` | Danh sách phiên, tín hiệu hook mới nhất, lịch sử thời gian lượt theo cấu hình | Phiên và tín hiệu: người dùng đóng phiên đã dừng. Lịch sử: Desk thoát |
| `desk/src/agents/launch_queue.rs` | Lượt mở đang chờ hoặc đang giữ suất, mức tải máy, thống kê cấp suất | Lượt mở xong, bị hủy hoặc hết hạn |
| `desk/src/agents/catalog.rs` | Danh mục model và trạng thái đăng nhập của từng agent | Đổi chương trình, nhà cung cấp, thư mục cấu hình hoặc địa chỉ |
| `desk/src/agents/circuit.rs` | Lịch chờ thử lại của từng địa chỉ model | Dò thành công hoặc gặp lỗi không phải tạm thời |
| `desk/src/session_impact.rs` | Nhật ký dòng sửa của từng thư mục, tách theo nhánh. Nằm ở tiến trình giữ phiên | Đóng phiên cuối cùng của thư mục |
| `desk/src/session_impact/service.rs` | Kênh nhận lần sửa và chỗ của từng phiên trong nhật ký. Nằm ở tiến trình giữ phiên | Đóng phiên hoặc người dùng gỡ hook |
| `desk/src/session_impact/claude.rs` | Kênh nhận lần sửa của một phiên Claude còn mở hay không | Phiên dừng hoặc người dùng gỡ hook |
| `desk/src/worktree_command.rs` | Lý do lệnh setup hoặc archive bị dừng sớm | Đóng phiên |
| `desk/src/agent_sandbox.rs` | Số thứ tự của thư mục tạm | Desk thoát |
| `desk/src/mcp_delivery.rs` | Số thứ tự của tệp MCP tạm | Desk thoát |
| `desk/src/search_path.rs` | `PATH` do shell đăng nhập trả lời | Desk thoát |
| `desk/src/inbox.rs` | Danh sách hộp tin, trạng thái đã thấy và kết thúc đã xác nhận của từng phiên, thông báo bản mới | Phần danh sách còn trên đĩa |

### Terminal

| Tệp | Giữ gì | Mất hoặc đổi khi |
|---|---|---|
| `terminal/src/lib.rs` | Danh sách terminal đang mở, gồm cả terminal của agent | Đóng terminal |
| `terminal/src/client.rs` | Kết nối tới từng tiến trình giữ phiên, số lượt giữ mà nó cấp và phiên nào nằm ở tiến trình nào | Tiến trình đó thoát |
| `terminal/src/hosted.rs` | Mã thoát và bản sao đầu ra của terminal đã đóng | Danh sách phiên bỏ terminal đó |
| `desk/src/terminals.rs` | Số byte trang chưa hiện của từng kênh đầu ra và kênh nào đang bị khuất; terminal nào thuộc tab nào, ở thư mục và cây nào; lượt mở tab đang chạy và số lần trang tải lại | Kênh: trang tải lại. Tab: đóng terminal |

Phần dưới nằm trong bộ nhớ của tiến trình giữ phiên, không phải của Desk.

| Tệp | Giữ gì | Mất hoặc đổi khi |
|---|---|---|
| `terminal/src/session.rs` | Tiến trình, PTY, đầu ra chưa gửi và bản sao phần cuối của từng terminal | Đóng terminal |
| `terminal/src/host.rs` | Có Desk đang giữ tiến trình này không và số lượt giữ; hồ sơ của từng terminal và mã thoát của agent đã báo cho Desk chưa; lượt đọc đầu ra đang chờ | Quyền giữ: Desk đứt kết nối. Hồ sơ: đóng terminal, hoặc shell thoát lúc không có Desk |
| `terminal/src/guard.rs` | Nhóm tiến trình mà trình canh phải dọn | Terminal dừng |
| `terminal/src/process_tree.rs` | Lượt quét tiến trình đang chạy để các yêu cầu cùng lúc dùng chung | Lượt quét xong |

Desk và agent dùng chung một `Supervisor` của `flow-terminal`. Đóng cửa sổ chính, trang tải lại hoặc thoát Desk thì terminal và agent chạy tiếp, trang mới nối lại.

Host kiểm số lượt giữ sau khi nhận đủ yêu cầu. Ghi, dừng và đóng đã qua bước kiểm được phép hoàn tất sau khi Desk khác tiếp quản. Chuyển quyền không chờ PTY đang đầy. Lượt đọc đầu ra đang chờ giữ quyền tối đa 300 ms mỗi lần, nên Desk mới không phải đợi hết hạn chờ của Desk cũ. Các lượt ghi trên cùng PTY dùng chung một khoá ghi, nên không trộn byte của hai lượt. Desk mới quan sát đầu ra và trạng thái thoát, không nhận danh sách thao tác đang chờ. Yêu cầu cũ còn thiếu dữ liệu khi chuyển quyền bị từ chối khi nhận đủ, kể cả khi đã mở kết nối trước đó. Các ca tiếp quản trong [kiểm thử host](../../terminal/tests/host.rs) kiểm cả hai phía của thời điểm nhận.

### Hợp đồng vòng đời yêu cầu và phiên

Bảng này dùng giới hạn của [ADR-0028](../decisions/ADR-0028-session-host.md), [ADR-0030](../decisions/ADR-0030-desk-in-browser-for-development.md) và [vòng đời từ góc nhìn người dùng](overview.md#phiên-sống-tới-khi-nào). Quyền giữ trang Web, quyền giữ Host, và trạng thái công việc của nhà cung cấp agent là ba tín hiệu riêng.

| Chuyển tiếp | Nơi quyết định | Kết quả và nghĩa vụ dọn | Bằng chứng và giới hạn |
|---|---|---|---|
| Lệnh IPC hoàn tất, shell hoặc agent thoát | Desk native hoặc cầu Web trả đúng lượt gọi. Supervisor lấy mã thoát từ phiên. | Trả kết quả một lần cho nơi gọi còn giữ quyền. Khi phiên thoát, còn giữ phần đầu ra cuối và mã thoát theo quy tắc xác nhận của Host. Supervisor dọn tiến trình con còn thuộc phiên. | [IPC Web](../../web/tests/page.rs), [terminal Desk](../../desk/tests/terminals.rs), [Host](../../terminal/tests/host.rs). Mã thoát và đầu ra mô tả tiến trình, không xác nhận nhà cung cấp đã hoàn thành yêu cầu. |
| Trang Web mất phản hồi HTTP, đứt luồng hoặc bị trang khác thay | Server cấp quyền theo trang. Bridge giữ các lời gọi đang chờ của trang đó. | Lệnh đã nhận có thể đã chạy. Bridge báo chưa biết kết quả cho lời gọi chưa hoàn tất, lấy chúng khỏi danh sách chờ và không tự phát lại. Server bỏ trả lời trễ của trang cũ, kể cả hai trang dùng cùng mã lượt. Lời gọi của trang mới độc lập. | [Fixture HTTP](../../web/tests/server.rs) kiểm nhận đúng một lần dù mất phản hồi và thay chủ. [Bridge](../../ui/web/bridge.test.ts) kiểm kết quả đã nhận, lời gọi chưa xong, phản hồi trễ và không phát lại. |
| Desk khác nhận Host | Host kiểm số lượt giữ sau khi nhận đủ yêu cầu. | Host tiếp tục giữ phiên và đầu ra. Yêu cầu cũ chưa được chấp nhận bị từ chối nếu hai phía hỗ trợ số lượt giữ. Lượt ghi, dừng hoặc đóng đã được chấp nhận có thể hoàn tất sau khi đổi chủ. | [Ca tiếp quản Host](../../terminal/tests/host.rs) kiểm trước và sau điểm chấp nhận. Bản tương thích không cấp hoặc gửi số chỉ chặn trên kết nối mở trước khi bị thay. Host cũ tương thích giữ các phiên sẵn có tới khi chúng kết thúc. Khác phiên bản giao thức thì Desk báo hai phiên bản, không nối phiên hay gửi lệnh thao tác; phiên trên Host vẫn chạy. |
| Hủy rõ ràng hoặc hết hạn | Lệnh cụ thể quyết định hủy và dọn. Host giữ quyền với thao tác PTY. | Yêu cầu dừng, lấy kết quả kết thúc và đóng có hạn chờ 60 giây. Lượt chờ đầu ra có thể nhường quyền; các yêu cầu Host khác chờ phản hồi hoặc phát hiện Host đã mất. Dừng tất cả là kết thúc có chủ ý và phải dọn các tiến trình thuộc phiên. Lượt chờ bị ngắt không xác nhận công việc phía agent. | [Terminal Desk](../../desk/tests/terminals.rs), [Host](../../terminal/tests/host.rs) kiểm chờ, huỷ lúc cạn descriptor và dọn khi dừng. [Bridge](../../ui/web/bridge.test.ts) kiểm lời gọi kết thúc khi mất đường trả lời. |
| Cửa sổ, trang hoặc Desk khởi động lại; lõi dev Web dựng lại | Native thay vòng đời webview, dev Web thay kết nối. Host giữ PTY và hồ sơ cho Desk hoặc trang kế tiếp. | Dọn kênh của trang cũ, nối đúng phiên và báo phần đầu ra đã mất. Phục hồi trạng thái phiên qua Host, không phát lại lời gọi IPC. Trang native đã đóng không còn nơi nhận callback cũ; người dùng kiểm trạng thái mới sau khi mở lại. | [Terminal Desk](../../desk/tests/terminals.rs) kiểm mở lại và đang mở dở, [Host](../../terminal/tests/host.rs) kiểm Desk bị buộc thoát, [Web](../../web/tests/server.rs) kiểm lõi chạy lại. Dev Web không giữ được phiên nếu nơi mở lệnh chủ động dừng mọi tiến trình con. |
| Host lỗi hoặc bị dừng | Desk nhận lỗi kết nối Host; trình canh dọn nhóm tiến trình thuộc Host bị mất. | Phiên mất được báo là lỗi, không biến thành phiên đã hoàn thành. Host khác và phiên không thuộc Host đó vẫn có thể được dùng. Bản ghi của CLI agent vẫn có thể mở theo hỗ trợ của adapter. | [Terminal Desk](../../desk/tests/terminals.rs), [Host](../../terminal/tests/host.rs), [agent](../../desk/tests/agents.rs). Hiện trạng khi còn PID nhưng thiếu bằng chứng provider vẫn chưa xác nhận kết quả provider. |
| Máy ngủ rồi thức; đăng xuất, khởi động lại hoặc tắt máy | Hệ điều hành chi phối tiến trình và kết nối nhà cung cấp. | Sau ngủ, phiên còn sống có thể nối lại, nhưng lượt provider đang trả lời có thể bị CLI cắt. Đăng xuất hoặc tắt máy có thể dừng phiên; Desk hỏi khi còn mở theo quy tắc đã chốt. Không hứa giữ qua khởi động lại. | [Số đo thực tế trước đây](measurements.md#ngủ-khi-agent-đang-trả-lời) và [phép thử trả lời yêu cầu thoát](../../quit/tests/delegate.rs). Không dùng phép thử giả lập để xác nhận đăng xuất hoặc tắt máy thật. Lượt đo bền và gói WebKit ở ứng viên mới thuộc #366. |

### Tìm kiếm, hỏi mã và lịch sử

| Tệp | Giữ gì | Mất hoặc đổi khi |
|---|---|---|
| `desk/src/commands.rs` | Cờ hủy của từng lượt tìm | Lượt tìm xong; lượt mới hủy các lượt cũ |
| `desk/src/ask.rs` | Lượt hỏi đang chạy | Lượt hỏi xong; lượt mới hủy lượt cũ |
| `src/past_sessions.rs` | Phiên cũ đã đọc trong vùng được phép | Vùng đổi hoặc người dùng đọc lại |
| `src/agent_usage.rs` | Bộ đếm đã tách của từng tệp nhật ký | Tệp nhật ký đổi thì đọc lại |

### Cửa sổ và máy

| Tệp | Giữ gì | Mất hoặc đổi khi |
|---|---|---|
| `desk/src/window.rs` | Câu hỏi thoát đang mở, câu trả lời, lượt mở hộp xác nhận | Người dùng trả lời |
| `desk/src/updates.rs` | Lần kiểm bản mới đang chạy và bản mới đã thấy | Tắt kiểm tra hoặc đóng cửa sổ chính |
| `desk/src/monitor.rs` | Mẫu đo tài nguyên, mức dùng theo ứng dụng và lần gần nhất có người đọc số đo | Mẫu quá khoảng dài nhất bị bỏ |
| `desk/src/panel.rs` | Thẻ đang mở của bảng tài nguyên | Đóng bảng |
| `desk/src/menu_bar.rs` | Hình đang hiện của từng mục trên thanh menu | Mẫu đo mới |
| `quit/src/lib.rs` | Hàm trả lời macOS khi được yêu cầu thoát | Desk thoát |
| `web/src/door.rs` | Mã phiên và mã vào một lần của bản web khi phát triển | Mã vào mất khi dùng hoặc khi có mã mới |
| `web/src/outbox.rs` | Luồng của trang đang mở trong bản web và số byte trang chưa đọc | Trang khác mở, trang đóng hoặc trang đọc không kịp |

## Trong bộ nhớ của trang

Trang tải lại hoặc đóng cửa sổ chính thì mất hết phần này.

| Tệp | Giữ gì |
|---|---|
| `ui/src/interfaceStore.ts` | Bố cục và cài đặt giao diện, ghi xuống `settings.json` sau mỗi lần đổi |
| `ui/src/screens/ReviewContext.tsx` | Nhận xét và diff đang soát của từng cây |
| `ui/src/screens/Workspace.tsx` | Nghiệm thu và phiên được xem cùng |
| `ui/src/screens/useAgentRequest.ts` | Yêu cầu đang soạn cho agent |
| `ui/src/screens/WorkspaceSearch.tsx` | Câu tìm, phạm vi và chỗ khớp |
| `ui/src/screens/WorkspaceAsk.tsx` | Câu hỏi, câu trả lời và bản nháp của từng cây |
| `ui/src/fileLists.ts` | Tên tệp của các worktree đang cần |
| `ui/src/screens/terminalSession.ts` | Màn hình xterm của từng terminal, dựng lại từ phần Desk phát lại |

## Trên đĩa

Desk ghi tệp của mình cạnh `settings.json`, trong thư mục cấu hình của người dùng. Tệp trong worktree chỉ đổi qua các lệnh ghi Git ở [An toàn](security.md#ghi-git-khi-người-dùng-bấm).

| Tệp | Nơi lưu | Giữ gì | Hết khi |
|---|---|---|---|
| `desk/src/settings.rs` | `settings.json` | Mọi cài đặt | Người dùng đổi |
| `desk/src/inbox.rs` | `inbox.json` | 200 mục hộp tin gần nhất | Mục mới đẩy mục cũ nhất ra và đếm |
| `desk/src/agent_hooks.rs` | `agent-hooks.jsonl` | Tín hiệu hook của các phiên | Desk mở mà không còn agent nào chạy; tệp vượt 1 MiB |
| `desk/src/mcp_delivery.rs` | `mcp-sessions/` | Server MCP của từng phiên | Phiên dừng; tệp sót được dọn khi Desk mở |
| `desk/src/agent_sandbox.rs` | `flow-agent-<pid>-<số>` trong thư mục tạm của hệ thống | Tệp tạm của từng phiên | Phiên dừng; Desk bị buộc thoát thì thư mục còn sót |
| `src/handoff_store.rs` | `~/.flow-local/handoffs` | Bản bàn giao theo repo và nhiệm vụ | Người dùng xoá |
| `src/mcp_access.rs` | `~/.flow-local-mcp` | Quyền MCP theo thư mục | Người dùng thu hồi |

`desk/src/settings.rs` là nơi duy nhất ghi `settings.json`. Mỗi mục có một module hiểu nội dung của nó và ghi qua `SettingsFile::change`, giữ nguyên mục nó không biết:

| Mục | Module |
|---|---|
| `agents`, `agent_permission`, `worktree_directory` | `desk/src/agents/registry.rs` |
| `closed_to_agents` | `desk/src/closed_paths.rs` |
| `mcp_servers` | `desk/src/mcp_servers.rs` |
| `worktree_setup` | `desk/src/worktree_setup.rs` |
| `inbox` | `desk/src/inbox.rs` |
| `interface`, `update_checks`, `pull_watch`, `connection_checks`, `usage_sources` | `desk/src/settings.rs` |

`SettingsFile::change` khoá thư mục chứa `settings.json` từ lúc đọc tới lúc ghi xong, nên hai Desk mở cùng lúc ([ADR-0029](../decisions/ADR-0029-several-desks.md)) không đè thay đổi của nhau. Chờ quá 5 giây thì báo lỗi, không ghi. `inbox.json` dùng chung khoá này: mỗi lần ghi, Desk đọc lại tệp, thêm mục mới của mình với mã tiếp theo và giữ mục đã đọc của cả hai. Desk chỉ thấy mục của Desk kia ở lần ghi kế tiếp, và không mở được tab của phiên bên đó. Tệp hỏng lúc Desk đang mở thì không ghi đè, hộp tin nêu lý do. Desk mở sau không xoá `agent-hooks.jsonl` khi Desk kia còn terminal hoặc agent.
