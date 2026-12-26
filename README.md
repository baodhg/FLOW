# FLOW

*English: [contributing guide](CONTRIBUTING.md) · [security policy](SECURITY.md)*

Trợ lý lập trình chạy trên chính máy của bạn: hiểu codebase, tôn trọng luật của dự án, không gửi mã nguồn ra ngoài.

> Giai đoạn đầu (0.1). Hiện chỉ đọc: hỏi đáp về mã, tìm mã, ghép ngữ cảnh và đo model. Chưa tự sửa mã.

## Chạy thử

Cần Rust 1.100 trở lên.

```sh
cargo build --release
./target/release/flow-local doctor
./target/release/flow-local search "refresh token" --repo ~/du-an
./target/release/flow-local context "sửa lỗi gia hạn phiên" --repo ~/du-an
```

| Lệnh | Việc |
|---|---|
| `ask` | Trả lời câu hỏi về mã, kèm `tệp:dòng` đã kiểm; cần `llama-server` đang chạy |
| `doctor` | Phần cứng, runtime model, FLOW Harness và số tệp đọc được |
| `search` | Tìm mã theo từ khoá, tên định danh hay câu hỏi, trả `tệp:dòng` |
| `context` | Ghép luật dự án với mã liên quan trong một ngân sách token |
| `bench` | Đo `llama-server` đang chạy bằng prompt lấy từ mã thật |
| `repos <dir>` | Liệt kê repo và worktree theo độ sâu giới hạn, kèm trạng thái git |
| `diff <worktree>` | Đọc diff so với nhánh worktree gốc, che dòng giống bí mật |

Thêm `--json` để công cụ khác đọc, theo [một chuẩn chung](docs/architecture/output-contract.md) cho dữ liệu, lỗi và phân trang. Thêm `-v` để xem log.

## Giữ việc dở để bàn giao

Chọn thư mục dự án ổn định cho `--repo` và dùng cùng thư mục khi chuyển agent. Bản JSON v1 do người dùng chọn chứa tóm tắt, quyết định, phần dở, kết quả kiểm tra và việc tiếp. Nếu đã cài phiên bản hỗ trợ bàn giao của FLOW Harness, gọi `$flow-handoff checkpoint` trong chat để soạn bản thật hoặc thử với dữ liệu hư cấu như bên dưới.

```sh
flow handoff example | ./target/release/flow-local handoff check
flow handoff example | ./target/release/flow-local handoff save --repo ~/du-an
./target/release/flow-local handoff list --repo ~/du-an
./target/release/flow-local handoff show renew-loan --repo ~/du-an
./target/release/flow-local handoff export renew-loan --repo ~/du-an | flow handoff check
./target/release/flow-local handoff delete renew-loan --repo ~/du-an
```

Không cần cài Harness nếu đã có bản v1. Đưa dữ liệu vào stdin, ví dụ `flow-local handoff save --repo ~/du-an < ban-giao.json`. Khi tạo, thay hoặc xóa, hãy đọc nội dung trên terminal rồi gõ `yes` để xác nhận. Mỗi nhiệm vụ chỉ giữ bản mới nhất trong `~/.flow-local/handoffs` cho đến khi thay hoặc xóa. Muốn giữ bản cũ, xuất trước bằng `export`. Lệnh này ghi JSON v1 ra stdout, có thể chứa nội dung riêng tư.

Để tiếp tục, xem lại bản xuất trước khi chia sẻ với agent nhận kèm `$flow-handoff continue`. Hãy kiểm tra mã thực tế và dừng các phiên còn ghi vào worktree. Bản bàn giao không chứa bản sao mã chưa commit. Xóa worktree có thể làm mất phần đó. Xem [giới hạn và quyền](docs/architecture/security.md).

## Dùng chung mã và luật qua MCP

Mỗi client mở một tiến trình cho một repo. Chọn client bạn tin cậy trước khi cấp quyền. Client dùng model trên mây có thể chuyển tiếp kết quả. Bộ lọc bí mật có thể bỏ sót dữ liệu.

1. Chạy lệnh sau từ terminal cá nhân. Thay đường dẫn bằng repo của bạn. Đọc lại repo và quyền rồi nhập `yes` để xác nhận.

   ```sh
   ./target/release/flow-local mcp-access local --repo ~/du-an
   ```

   Với repo có luật FLOW Harness, thêm `--harness /duong/dan/tuyet/doi/flow` ngay lúc cấp quyền. Chỉ dùng chương trình đã kiểm tra, nằm ngoài repo. Thiếu nguồn luật bắt buộc thì `flow_context` từ chối trả dữ liệu.

2. Cấu hình server stdio trong client. Thay cả hai đường dẫn bằng đường dẫn tuyệt đối. Với `local`, đặt riêng biến `FLOW_MCP_LOCAL_KEY` mà terminal vừa hiện trong môi trường của server này. Không ghi khóa vào repo hoặc cấu hình shell dùng chung.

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

4. Để dừng chia sẻ với tất cả client của repo, chạy lệnh sau rồi xác nhận.

   ```sh
   ./target/release/flow-local mcp-access revoke --repo ~/du-an
   ```

Để Desk tự gắn FLOW MCP với worktree của từng phiên, chạy lệnh dưới đây trên terminal rồi xác nhận bằng `yes`. Chỉ bật khi đồng ý cho agent chuyển tiếp mã chưa commit và luật dự án tới nhà cung cấp.

```sh
./target/release/flow-local mcp-access standard --repo ~/du-an --desk-worktrees
```

Dùng đường dẫn repo gốc. Quyền áp dụng cho các phiên mở hoặc tiếp tục tại đó và trong các worktree liên kết hợp lệ dưới thư mục đã chọn của Desk, kể cả worktree tạo thủ công. Quyền cũ giữ nguyên cho đến khi xác nhận lại. Để ngừng chia sẻ với worktree, cấp lại không kèm `--desk-worktrees` hoặc thu hồi. Các server tự thêm không đổi. [Chi tiết phạm vi](docs/decisions/ADR-0020-mcp-follows-session-worktree.md).

Chỉ chọn `local` cho client xử lý hoàn toàn tại máy. Nếu cho phép chuyển tiếp lên mây, thay `local` bằng `standard` để chia sẻ mã và luật, hoặc `extended` để chia sẻ thêm ghi nhớ và kế hoạch. Hai mức này áp dụng cho mọi client có thể khởi chạy FLOW dưới cùng tài khoản cho repo đó. Khi đổi quyền, khởi động lại server trong client. Thu hồi chặn lần trả tiếp theo, không xoá bản sao đã nhận. Xem [giới hạn quyền](docs/architecture/security.md) và [hợp đồng công cụ](docs/architecture/output-contract.md).

## Hỏi đáp

```sh
llama-server -m <model.gguf> --host 127.0.0.1 --ctx-size 34000 --port 8080 --parallel 1 --reasoning-budget 256 --reasoning-format deepseek --cache-ram 0
./target/release/flow-local ask "phiên đăng nhập hết hạn khi nào?" --repo ~/du-an
```

Máy từ 32 GB nên dùng Qwen3.6 35B-A3B UD-IQ4_XS, 17,7 GB. Bản này đúng 51 trong 60 câu của [lượt đo chính thức](docs/product/roadmap.md). Máy ít bộ nhớ hơn dùng được Qwen3.5 9B Q4_K_M, 5,68 GB, nhưng kém chính xác hơn.

Model khác cần hỗ trợ gọi công cụ và suy nghĩ. Máy chủ cần hỗ trợ `reasoning_budget_tokens`, tách `reasoning_content`, cung cấp `/props`, `/apply-template` và `/tokenize`. Cờ `--cache-ram 0` giúp tránh tăng swap với model lớn. Trong thử nghiệm 35B, khi bật bộ đệm, swap tăng từ 2,2 lên 9,8 GB.

FLOW tìm theo từ khoá hoặc chuỗi chính xác, liệt kê khai báo và đọc tối đa 120 dòng mỗi lần trong các tệp đã quét. Sau tối đa 16 thao tác, model phải trả lời từ bằng chứng đã xem hoặc nói thiếu bằng chứng. Mỗi lượt đọc và trả lời có tối đa 256 token suy nghĩ. Riêng `ask` mặc định dùng `--budget 32000 --limit 8`, gồm cả phần dành cho câu trả lời và tối đa tám đoạn mỗi lần tìm BM25. Để dùng trọn ngân sách, khởi động máy chủ với `--ctx-size 34000`. Đọc nhiều hơn có thể chậm hơn. Nếu ngữ cảnh máy chủ nhỏ hơn ngân sách, FLOW dùng mức của máy chủ và cảnh báo cả hai con số. `context` vẫn mặc định 8.000 token.

FLOW đối chiếu từng ý, báo phần chưa trả lời, số kết quả bỏ qua và số dòng rút ngắn. Trích dẫn đúng vị trí vẫn có thể nói về tính năng khác. Hãy đọc các dòng được dẫn trước khi dùng kết quả.

## Đo model

```sh
llama-server -m <model.gguf> --ctx-size 34000 --port 8080
./target/release/flow-local bench --repo ~/du-an --prompt-tokens 32768
```

## Dữ liệu của bạn

- Chỉ kết nối tới địa chỉ loopback, không qua proxy và không đi theo chuyển hướng.
- Bỏ qua tệp khoá và tệp môi trường; dòng giống bí mật bị che. Bộ lọc giảm rủi ro chứ không bắt được mọi trường hợp.
- Không lưu index hay lịch sử xuống đĩa.

FLOW Harness là phần bổ sung tuỳ chọn. Có nó thì ngữ cảnh kèm luật, plan và ghi nhớ của dự án.

Đọc thêm: [tài liệu dự án](docs/README.md)

## Giấy phép

[MIT](LICENSE-MIT) hoặc [Apache-2.0](LICENSE-APACHE), tuỳ bạn chọn.
