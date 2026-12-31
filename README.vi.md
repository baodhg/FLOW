*[English](README.md) · Tiếng Việt*

# FLOW

**One workspace. Any agent. Stay in FLOW.**

Agent có thể thay. Ngữ cảnh dự án của bạn thì không.

FLOW là không gian làm việc ưu tiên chạy tại máy, không phụ thuộc hãng agent nào. Mọi agent lập trình, trên mây hay AI local, làm việc trong Git worktree riêng, dùng chung một ngữ cảnh dự án qua MCP và bàn giao việc mà không đứt mạch.

[![CI](https://github.com/baodhg/FLOW/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/baodhg/FLOW/actions/workflows/ci.yml) [![Giấy phép: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3f5cff)](#giấy-phép)

> Giai đoạn đầu (0.2). Bản phát hành chỉ có mã nguồn cho tới khi Desk được ký và notarize, nên cần tự dựng từ mã nguồn. Ứng dụng Desk dành cho macOS, giao diện mặc định tiếng Anh, chọn được tiếng Việt trong Cài đặt.

## Xem trước

![Nhiều agent chạy trong các worktree riêng, đang mở diff của một nhánh](assets/desk-review.png)

*Bản xem trước giao diện với dữ liệu mẫu: agent xếp theo worktree và diff của một nhánh.*

![Trang cài đặt liệt kê server MCP dùng chung giữa các agent](assets/desk-mcp.png)

*Bản xem trước giao diện với dữ liệu mẫu: server MCP khai một lần, dùng chung cho từng agent.*

## Vì sao có FLOW?

- **Ngữ cảnh dự án phải sống lâu hơn agent.** Phần tìm mã, luật dự án và bản bàn giao nằm trên máy bạn, không thuộc riêng agent nào. Đổi agent hay đổi model thì chúng vẫn còn.
- **Các agent giẫm chân nhau.** Mặc định FLOW cho mỗi agent một Git worktree riêng, cây bạn đang làm giữ nguyên.
- **Nhiều agent thì khó theo dõi.** Một cửa sổ cho biết agent nào đang chạy, đang chờ bạn, đã xong hay bị lỗi, và tệp nào đã đổi.
- **Agent trên mây và AI local đều có chỗ.** Chạy agent trên mây khi bạn muốn, hoặc hỏi một model chạy hoàn toàn trên máy bạn.

## Tính năng chính

### Desk, ứng dụng trên máy

Desk đã dùng được và vẫn đang làm tiếp. Phần đã có:

| Tính năng | Bạn làm được gì |
|---|---|
| Worktree | Mở nhiều repo và worktree trong một cửa sổ, chạy lệnh cài đặt khi tạo worktree |
| Agent | Chạy nhiều agent cùng lúc, xem trạng thái, dừng từng agent, xem nhánh và tệp chúng đã đụng tới |
| Terminal | Mở shell của bạn trong worktree bất kỳ, có tab và chia ô |
| Soát diff | Đọc diff theo tệp và dòng, ghi nhận xét vào dòng rồi gửi cho agent của worktree đó. Đóng Desk là mất nhận xét |
| Hộp tin | Xem agent nào đang chờ, đã xong hoặc lỗi, bấm để tới đúng tab |
| Lịch sử phiên | Đọc các phiên cũ lưu trên máy của những agent có hỗ trợ lịch sử và tiếp tục chúng |
| Server MCP dùng chung | Thêm server một lần, bật theo từng agent và từng repo. Chưa hỗ trợ OAuth |
| Thống kê token | Xem số token từ nhật ký trên máy của những agent được hỗ trợ, sau khi bạn bật từng nguồn |
| Kiểm tra bản mới | Nhận thông báo khi có bản mới. FLOW không tự tải hay cài |

Các mục Model, Chia sẻ, Harness và Swap trên thanh trạng thái của Desk còn là dữ liệu mẫu và có ghi rõ.

### AI local

`flow-local ask` trả lời câu hỏi về mã bằng model chạy ngay trên máy bạn. FLOW chỉ gửi câu hỏi và mã tới địa chỉ loopback, không gửi tới dịch vụ trên mây.

- Model tìm và đọc repo theo từng bước, rồi trả lời kèm trích dẫn `tệp:dòng`.
- FLOW đối chiếu từng trích dẫn với mã nguồn và báo phần chưa trả lời được.
- Ở lượt đo đã ghi lại, 51 trên 60 câu đúng và 116 trên 116 trích dẫn khớp mã nguồn. Lượt đó dùng bản `7ec47e2` với Qwen3.6 35B-A3B UD-IQ4_XS, cấu hình mặc định, trên một máy Apple M6 32 GB, ngày 2026-12-26. Xem [Số đo](#số-đo).
- Bạn chọn model, và `bench` đo model đó trên chính máy bạn.

Chạy `flow-local ask` trong terminal hoặc mở **Hỏi mã** trong Desk. Trong Desk, bấm vào trích dẫn để mở mã nguồn ở đúng worktree đã hỏi. Tính năng này chỉ đọc mã và chưa có qua MCP.

### Ngữ cảnh dự án dùng chung

- Tìm mã theo từ khoá, tên định danh, câu hỏi hoặc khớp chính xác.
- Ghép luật dự án với mã liên quan trong một ngân sách token.
- Cung cấp công cụ chỉ đọc cho client MCP qua stdio, theo quyền bạn cấp cho từng repo.
- Lưu, xem lại và xuất bản bàn giao. Chưa có phần tự tiếp tục nhiệm vụ.

Các phần này chạy trong `flow-local`, không sửa mã của bạn. Agent bạn chạy trong Desk thì có thể sửa, trong phạm vi quyền bạn cấp.

## Adapter agent hiện có

"Any agent" là hướng đi, và danh sách này đang mở rộng. Adapter cho FLOW biết cách làm việc với một agent dòng lệnh. Muốn thêm adapter, làm theo [hướng dẫn](CONTRIBUTING.md#add-an-agent-adapter) (tiếng Anh).

| | Claude Code | Codex | opencode | Antigravity CLI (agy) | Agent chưa có adapter |
|---|---|---|---|---|---|
| Mã được gửi tới | Anthropic | OpenAI | Không đâu cả, model chạy tại máy | Google | Nhà cung cấp bạn khai báo |
| Chạy trong worktree, có terminal và diff | Có | Có | Có | Có | Có, sau khi bạn khai báo chương trình |
| Trạng thái qua hook | Có | Có | Không, trạng thái đoán từ đầu ra | Không, trạng thái đoán từ đầu ra | Không, trạng thái đoán từ đầu ra |
| Chọn model, mức suy nghĩ và quyền | Có | Có | Model và quyền | Model và quyền | Không, bạn tự truyền tham số |
| Server MCP dùng chung từ Desk | Có | Có, trừ server SSE | Có, trừ server SSE | Không | Không |
| Lịch sử phiên và tiếp tục phiên | Có | Có | Không | Không | Không |
| Logo | Có | Có | Biểu tượng model tại máy | Có | Biểu tượng trung tính |

Agent chưa có adapter vẫn chạy được. Hiện chưa có biểu mẫu cho việc này, nên hãy khai báo trong `~/Library/Application Support/FLOW/settings.json`, giữ nguyên các mục đã có trong tệp, rồi mở lại Desk:

```json
{
  "agents": [
    {
      "name": "my-agent",
      "program": "my-agent",
      "arguments": [],
      "provider": "Tên nhà cung cấp nhận mã của bạn, hoặc local",
      "enabled": true
    }
  ]
}
```

FLOW hiện đúng tên nhà cung cấp bạn ghi và không kiểm chứng được. Logo agent thuộc về từng hãng, không có nghĩa là được hãng bảo trợ.

## Bắt đầu nhanh

Cần Git và Rust 1.100 trở lên. FLOW phát triển trên macOS, phần dòng lệnh được kiểm thêm trên Ubuntu.

| Nền tảng | Desk | Dòng lệnh |
|---|---|---|
| macOS trên Apple silicon | Hỗ trợ, đã thử trên macOS 27.3 | Hỗ trợ |
| Ubuntu | Chưa thử | Hỗ trợ, CI kiểm |
| Mac Intel, Windows | Chưa thử | Chưa thử |

```sh
git clone https://github.com/baodhg/FLOW.git
cd FLOW
```

### Mở Desk

Desk cần macOS và Node.js 24 trở lên. Các agent của bạn cần được cài và đăng nhập riêng.

```sh
cd ui && npm ci && npm run build && cd ..
cargo run --locked -p flow-desk -- ~/du-an
```

Để dựng gói ứng dụng, cài Tauri CLI trước:

```sh
cargo install tauri-cli --version 2.13.0 --locked
cd desk && cargo tauri build -- --locked
```

Gói nằm ở `target/release/bundle/macos/FLOW.app`. Gói chưa được ký bằng Developer ID, nên chỉ dùng trên máy Mac đã dựng ra nó.

Muốn cập nhật hoặc quay về bản cũ thì chuyển sang phiên bản cần dùng rồi dựng lại. Agent và terminal đang chạy được giữ qua các bản có tiến trình giữ phiên. Bản 0.2.0 chưa có, nên hãy kết thúc các phiên trước khi chuyển từ hoặc về 0.2.0.

### Dùng dòng lệnh

Dựng, tìm mã và ghép ngữ cảnh không cần model.

```sh
cargo build --release --locked
./target/release/flow-local doctor
./target/release/flow-local search "refresh token" --repo ~/du-an
./target/release/flow-local context "sửa lỗi gia hạn phiên" --repo ~/du-an
```

| Lệnh | Việc |
|---|---|
| `ask` | Trả lời câu hỏi về mã, kèm `tệp:dòng` đã kiểm; cần `llama-server` đang chạy |
| `doctor` | Phần cứng, runtime model, FLOW Harness và số tệp đọc được |
| `search` | Tìm mã theo từ khoá, tên định danh hay câu hỏi, trả `tệp:dòng` |
| `find` | Tìm mọi chỗ khớp chính xác trong một thư mục, có tuỳ chọn hoa thường, nguyên từ và biểu thức chính quy |
| `context` | Ghép luật dự án với mã liên quan trong một ngân sách token |
| `bench` | Đo `llama-server` đang chạy bằng prompt lấy từ mã thật |
| `repos <dir>` | Liệt kê repo và worktree theo độ sâu giới hạn, kèm trạng thái git |
| `diff <worktree>` | Đọc diff so với nhánh gốc, che dòng giống bí mật |
| `handoff` | Kiểm, lưu, liệt kê, xem, xuất và xoá bản bàn giao |
| `mcp-access` | Cấp hoặc thu hồi quyền MCP cho một repo |
| `mcp` | Cung cấp công cụ chỉ đọc qua stdio cho một repo đã được cấp quyền |

Lệnh có tuỳ chọn `--json` theo [một chuẩn chung](docs/architecture/output-contract.md) cho dữ liệu, lỗi và phân trang. Thêm `-v` để xem log.

### Hỏi đáp về mã

```sh
llama-server -m <model.gguf> --host 127.0.0.1 --ctx-size 34000 --port 8080 --parallel 1 --reasoning-budget 256 --reasoning-format deepseek --cache-ram 0
./target/release/flow-local ask "phiên đăng nhập hết hạn khi nào?" --repo ~/du-an
```

Máy từ 32 GB nên dùng Qwen3.6 35B-A3B UD-IQ4_XS (17,7 GB). Máy ít bộ nhớ hơn dùng được Qwen3.5 9B Q4_K_M (5,68 GB), nhưng kém chính xác hơn.

Model khác cần hỗ trợ gọi công cụ và suy nghĩ. Máy chủ cần hỗ trợ `reasoning_budget_tokens`, tách `reasoning_content`, cung cấp `/props`, `/apply-template` và `/tokenize`. Cờ `--cache-ram 0` giúp tránh tăng swap với model lớn. Trong thử nghiệm 35B, khi bật bộ đệm này, swap tăng từ 2,2 lên 9,8 GB.

Model tìm được theo từ khoá hoặc chuỗi chính xác, liệt kê khai báo và đọc tối đa 120 dòng mỗi lần trong các tệp đã quét. Sau tối đa 16 thao tác, model phải trả lời từ bằng chứng đã xem hoặc nói thiếu bằng chứng. Mỗi lượt đọc và trả lời có tối đa 256 token suy nghĩ.

`ask` mặc định dùng `--budget 32000 --limit 8`. Ngân sách gồm cả phần dành cho câu trả lời, còn giới hạn là số đoạn mỗi lần tìm theo từ khoá. Để dùng trọn ngân sách, khởi động máy chủ với `--ctx-size 34000`. Nếu ngữ cảnh máy chủ nhỏ hơn, FLOW dùng mức của máy chủ và cảnh báo cả hai con số. Đọc nhiều hơn có thể chậm hơn. `context` vẫn mặc định 8.000 token.

FLOW đối chiếu từng ý, báo phần chưa trả lời, số kết quả bỏ qua và số dòng rút ngắn. Trích dẫn đúng vị trí vẫn có thể nói về tính năng khác, nên hãy đọc các dòng được dẫn trước khi dùng kết quả.

### Đo model

```sh
llama-server -m <model.gguf> --ctx-size 34000 --port 8080
./target/release/flow-local bench --repo ~/du-an --prompt-tokens 32768
```

### Dùng chung mã và luật qua MCP

Mỗi client mở một tiến trình cho một repo. Chỉ cấp quyền cho client bạn tin cậy. Client dùng model trên mây có thể chuyển tiếp kết quả, và bộ lọc bí mật có thể bỏ sót dữ liệu.

1. Chạy lệnh sau từ terminal cá nhân, thay đường dẫn bằng repo của bạn. Đọc lại repo và quyền rồi nhập `yes` để xác nhận.

   ```sh
   ./target/release/flow-local mcp-access local --repo ~/du-an
   ```

   Với repo có luật FLOW Harness, thêm `--harness /duong/dan/tuyet/doi/flow` ngay lúc cấp quyền. Chỉ dùng chương trình đã kiểm tra, nằm ngoài repo. Thiếu nguồn luật bắt buộc thì `flow_context` từ chối trả dữ liệu.

2. Cấu hình server stdio trong client, dùng đường dẫn tuyệt đối cho cả hai giá trị. Với `local`, đặt `FLOW_MCP_LOCAL_KEY` bằng khoá terminal vừa hiện, chỉ trong môi trường của server này. Không ghi khoá vào repo hoặc cấu hình shell dùng chung.

   ```json
   {
     "mcpServers": {
       "flow": {
         "command": "/duong/dan/flow-local",
         "args": ["mcp", "--repo", "/duong/dan/du-an"]
       }
     }
   }
   ```

3. Gọi `flow_status` để kiểm tra. Thử `flow_search` với `{"query":"refresh token","limit":2}` rồi `flow_context` với `{"task":"gia hạn phiên"}`. Nếu có trang tiếp theo, truyền `meta.page.next_cursor` vào `cursor` cùng truy vấn.

4. Để dừng chia sẻ với tất cả client của repo, chạy lệnh sau rồi xác nhận:

   ```sh
   ./target/release/flow-local mcp-access revoke --repo ~/du-an
   ```

Để Desk tự gắn FLOW MCP với worktree của từng phiên, chạy lệnh dưới đây trên terminal rồi xác nhận bằng `yes`. Chỉ bật khi đồng ý cho agent chuyển tiếp mã chưa commit và luật dự án tới nhà cung cấp.

```sh
./target/release/flow-local mcp-access standard --repo ~/du-an --desk-worktrees
```

Dùng đường dẫn repo gốc. Quyền áp dụng cho các phiên mở hoặc tiếp tục tại đó và trong các worktree liên kết hợp lệ dưới thư mục đã chọn của Desk, kể cả worktree tạo thủ công. Quyền cũ giữ nguyên cho đến khi xác nhận lại. Để ngừng chia sẻ với worktree, cấp lại không kèm `--desk-worktrees` hoặc thu hồi.

Nếu chưa chọn thư mục worktree hoặc worktree nằm ngoài phạm vi, FLOW MCP trả lỗi kèm lý do. Agent và các server tự thêm vẫn hoạt động. [Chi tiết phạm vi](docs/decisions/ADR-0020-mcp-follows-session-worktree.md).

Chỉ chọn `local` cho client xử lý hoàn toàn tại máy. Nếu cho phép chuyển tiếp lên mây, dùng `standard` để chia sẻ mã và luật, hoặc `extended` để chia sẻ thêm ghi nhớ và kế hoạch. Hai mức này áp dụng cho mọi client có thể khởi chạy FLOW dưới cùng tài khoản cho repo đó. Khi đổi quyền, khởi động lại server trong client. Thu hồi chặn lần trả tiếp theo, không xoá bản sao đã nhận. Xem [giới hạn quyền](docs/architecture/security.md) và [hợp đồng công cụ](docs/architecture/output-contract.md).

### Giữ việc dở để bàn giao

Bản bàn giao là tệp JSON v1 chứa tóm tắt, quyết định, phần dở, kết quả kiểm tra và việc tiếp theo mà bạn chọn giữ. Dùng cùng một thư mục dự án ổn định cho `--repo` khi chuyển agent.

Nếu phiên bản FLOW Harness của bạn hỗ trợ bàn giao, gọi `$flow-handoff checkpoint` trong chat để soạn bản thật, hoặc thử với dữ liệu hư cấu:

```sh
flow handoff example | ./target/release/flow-local handoff check
flow handoff example | ./target/release/flow-local handoff save --repo ~/du-an
./target/release/flow-local handoff list --repo ~/du-an
./target/release/flow-local handoff show renew-loan --repo ~/du-an
./target/release/flow-local handoff export renew-loan --repo ~/du-an | flow handoff check
./target/release/flow-local handoff delete renew-loan --repo ~/du-an
```

Không cần Harness nếu đã có tệp v1: `flow-local handoff save --repo ~/du-an < ban-giao.json`. Khi lưu, thay hoặc xoá, FLOW hiện nội dung và chờ bạn gõ `yes`. Mỗi nhiệm vụ chỉ giữ bản mới nhất trong `~/.flow-local/handoffs` cho đến khi thay hoặc xoá. Muốn giữ bản cũ thì xuất trước bằng `export`. Lệnh này ghi JSON v1 ra stdout, có thể chứa nội dung riêng tư.

Để tiếp tục, xem lại bản xuất trước khi chia sẻ với agent nhận kèm `$flow-handoff continue`. Hãy kiểm tra mã thực tế và dừng các phiên còn ghi vào worktree. Bản bàn giao không chứa mã chưa commit, nên xoá worktree có thể làm mất phần đó. Xem [giới hạn và quyền](docs/architecture/security.md).

## Kiến trúc và khả năng mở rộng

Agent là phần thay được. Ngữ cảnh dự án là phần FLOW giữ. Mã được chia theo ranh giới đó, để thêm một agent không phải viết lại không gian làm việc.

```mermaid
flowchart TD
    Desk["Desk<br/>Tauri + React"] --> Core["Lõi: flow-local<br/>Rust"]
    Desk --> Adapters["Adapter agent"]
    Adapters --> Agents["Agent trên mây và tại máy<br/>mặc định mỗi agent một worktree"]
    Clients["Client MCP"] --> MCP["MCP qua stdio<br/>chỉ đọc"]
    MCP --> Core
    Core --> Handoff["Kho bàn giao<br/>trên máy bạn"]
    Core --> Model["llama-server<br/>chỉ loopback"]
    Core -. tuỳ chọn .-> Harness["FLOW Harness<br/>repo riêng"]
```

| Phần | Vai trò | Mức hoàn thành |
|---|---|---|
| Desk | Worktree, agent, terminal, soát diff và commit | Một phần: đã dùng được, vẫn đang làm tiếp |
| Lõi (`flow-local`) | Tìm mã, ghép ngữ cảnh, hỏi đáp có trích dẫn | Phần chính đã xong; tìm chính xác trên nhiều repo có một phần |
| MCP | Tìm mã, ngữ cảnh và trạng thái chỉ đọc cho client được phép | Đã xong |
| Bàn giao | Lưu trạng thái mới nhất của nhiệm vụ trên máy | Một phần: lưu, xem lại và xuất |
| [FLOW Harness](https://github.com/baodhg/FLOW-Harness) | Luật, plan và ghi nhớ cho agent, ở repo riêng | Phần tích hợp đã xong, tuỳ chọn |

### Thiết kế để mở rộng

Phần đã có trong mã:

- **Một hợp đồng adapter.** [`adapter.rs`](desk/src/agent_launch/adapter.rs) định nghĩa những gì adapter khai báo được. Thêm một agent dòng lệnh là đăng ký ở đó, viết một module cùng thư mục và test bằng CLI giả.
- **Khả năng nào có thì bật.** Mỗi adapter chỉ khai báo thứ agent của nó có: tuỳ chọn khởi chạy, hỏi danh sách model, tiếp tục phiên, cách nhận server MCP và tệp cấu hình MCP. FLOW không đoán phần còn lại.
- **Hoạt động và hội thoại đã chuẩn hoá.** [`agent_protocol.rs`](src/agent_protocol.rs) định nghĩa sự kiện hoạt động và hội thoại dùng chung, không phụ thuộc định dạng riêng của agent nào.
- **Cấu hình tách khỏi phiên đang chạy.** [`registry.rs`](desk/src/agents/registry.rs) giữ cài đặt agent và danh sách model. [`supervisor.rs`](desk/src/agents/supervisor.rs) chạy và dừng phiên.
- **Một lõi.** Dòng lệnh, server MCP và Desk cùng dùng thư viện `flow-local` trong [`src/`](src/lib.rs), nên luật lọc và tìm kiếm nằm ở một chỗ.

Phần còn là hướng đi:

- Hook, lịch sử phiên và thống kê token chưa nằm trong hợp đồng adapter. Mỗi phần có bộ đọc riêng và phải làm thêm cho agent mới.
- Adapter được biên dịch cùng FLOW. Chưa cài được adapter dưới dạng plugin.
- Agent trong Desk chưa tự nhận ngữ cảnh FLOW MCP theo đúng worktree của mình. Bạn cấu hình server MCP của FLOW cho từng repo.
- Bản bàn giao do bạn lưu và xem lại. Chưa agent nào tự nhận việc từ đó.

Đọc thêm [kiến trúc](docs/architecture/overview.md) và [an toàn](docs/architecture/security.md).

### Dữ liệu của bạn

Với `flow-local`:

- Chỉ kết nối tới địa chỉ loopback, không qua proxy và không đi theo chuyển hướng.
- Bỏ qua tệp khoá và tệp môi trường; dòng giống bí mật bị che. Bộ lọc giảm rủi ro chứ không bắt được mọi trường hợp.
- Không lưu index hay lịch sử xuống đĩa. Quyền MCP và bản bàn giao chỉ được lưu sau khi bạn xác nhận.

Với Desk:

- Agent trên mây bạn chạy gửi mã tới nhà cung cấp của nó. Desk ghi tên nhà cung cấp của từng agent, [bảng adapter](#adapter-agent-hiện-có) cũng liệt kê. Server MCP bạn thêm cũng có thể nhận dữ liệu.
- Mặc định Desk kiểm tra bản mới trên github.com. Desk không gửi phiên bản, hệ điều hành hay mã máy, và bạn tắt được việc này.
- Khi cửa sổ đang hiện, Desk đọc PR và trạng thái CI của nhánh bạn đang xem trên github.com bằng đăng nhập `gh` của bạn. GitHub thấy repo, tên nhánh và mã commit đã push. Bạn tắt được việc này.
- Cài đặt và tối đa 200 mục hộp tin được lưu trên máy. Nội dung terminal chỉ giữ trong bộ nhớ.

FLOW Harness là phần tuỳ chọn. Có nó thì ngữ cảnh kèm luật, plan và ghi nhớ của dự án.

## Số đo

Đo trên một máy, không phải trên nhiều nền tảng: Apple M6, bộ nhớ 32 GB.

| Phép đo | Kết quả | Điều kiện |
|---|---|---|
| Dung lượng Desk | 19,6 MiB | Gói ứng dụng release dựng từ `45a04692`, đã bỏ bảng ký hiệu, ngày 2026-12-31 |
| Từ lúc mở tới khi Desk dùng được | Trung vị 366 ms trong chín lần mở | Bản dựng `8aafb84`, ngày 2026-12-26, macOS 27.3, cắm điện, Docker Desktop và Orca đang mở, repo thử gồm bốn tệp. Lần mở đầu ngay sau khi dựng chậm hơn |
| Câu `ask` trả lời đúng | 51/60 | Bản `7ec47e2`, Qwen3.6 35B-A3B UD-IQ4_XS, cấu hình mặc định, ngày 2026-12-26 |
| Trích dẫn khớp nguyên văn | 116/116 | Cùng lượt đo trên |

Các số này thuộc về đúng những bản dựng đó, bản hiện tại có thể khác. Trích dẫn khớp không có nghĩa là kết luận đúng: có câu trả lời sai dù dẫn dòng có thật. [Lộ trình](docs/product/roadmap.md) ghi đủ cách đo và các câu trượt.

## Lộ trình

Những phần dưới đây chưa có:

- FLOW MCP trong Desk đi theo worktree của từng phiên agent.
- Adapter cho nhiều agent hơn.
- Tìm kiếm tốt hơn, để câu hỏi tiếng Việt tìm được mã tiếng Anh.
- Agent của chính FLOW đề xuất thay đổi, chạy test rồi chờ bạn duyệt.
- Tiếp tục nhiệm vụ từ plan và bản bàn giao của agent khác.
- Cùng giao diện đó trong trình duyệt, chạy từ localhost.

Mỗi mốc có một cổng đo. Xem [lộ trình đầy đủ](docs/product/roadmap.md).

## Đóng góp

Issue và pull request viết bằng tiếng Anh hay tiếng Việt đều được. Bắt đầu từ [hướng dẫn đóng góp](CONTRIBUTING.md) và làm theo [quy tắc ứng xử](CODE_OF_CONDUCT.md). Lỗ hổng bảo mật thì báo riêng theo [chính sách bảo mật](SECURITY.md).

[Mục lục tài liệu](docs/README.md) liệt kê toàn bộ tài liệu dự án.

## Giấy phép

[MIT](LICENSE-MIT) hoặc [Apache-2.0](LICENSE-APACHE), tuỳ bạn chọn.
