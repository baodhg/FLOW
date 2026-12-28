# Tổng quan sản phẩm

## FLOW là gì

Kim chỉ nam, người dùng chốt ngày 2026-12-26: "Agents are interchangeable. Your project context isn't." Agent có thể thay, ngữ cảnh dự án thì không.

FLOW là không gian làm việc ưu tiên chạy tại máy, không phụ thuộc hãng agent nào. Mọi agent lập trình, trên mây hay AI local, làm việc trong Git worktree riêng, dùng chung một ngữ cảnh dự án qua MCP và bàn giao việc mà không đứt mạch. Khẩu hiệu: "One workspace. Any agent. Stay in FLOW."

- Desk chạy nhiều agent, mặc định mỗi agent một worktree, và là nơi theo dõi, soát diff.
- Lõi `flow-local` tìm đúng mã, ghép với luật và quyết định của dự án, chia sẻ qua MCP và giữ bản bàn giao.
- AI local là phần ngang hàng: `ask` để model chạy tại máy trả lời, kèm trích dẫn đã kiểm. Về sau, FLOW tự đề xuất sửa mã.

Ba giá trị giữ nguyên: chạy tại máy, model có thể thay, kiến thức dự án thì giữ. FLOW không tự gửi mã ra ngoài. Agent trên mây do người dùng chọn thì gửi mã tới nhà cung cấp của nó và Desk ghi rõ điều đó (ADR-0014).

Người dùng đầu tiên là chủ dự án: một lập trình viên fullstack dùng MacBook Pro M6 32 GB, làm nhiều repo cùng lúc và thường chạy Docker cùng trình soạn thảo.

Người dùng có thể làm việc trực tiếp với FLOW. Từ mốc M2.5, agent và trình soạn thảo dùng chung khả năng tìm mã và ghép ngữ cảnh qua MCP (REQ-018). Các công cụ này dùng cùng lõi với CLI. Để hỏi model tại máy, dùng `flow-local ask` hoặc khung Hỏi mã trong Desk.

## Vấn đề cần giải

- Agent trên mây có hạn mức và cần gửi mã ra ngoài.
- Model nhỏ chạy tại chỗ không biết quy ước, nghiệp vụ và quyết định cũ của dự án.
- Máy 32 GB không đủ chỗ cho model lớn, context dài và môi trường phát triển cùng lúc.

Cách tiếp cận: model có thể thay, kiến thức dự án thì giữ. Phần FLOW đầu tư là tìm kiếm, ghép ngữ cảnh, kiểm chứng và đo đạc.

## Kiến trúc và khả năng mở rộng

Mọi thay đổi giữ ranh giới này: phần riêng của từng agent nằm sau adapter, ngữ cảnh dự án nằm trong lõi.

Đã có:

| Nguyên tắc | Trong mã |
|---|---|
| Thêm một CLI là đăng ký họ, viết một module và test bằng CLI giả | `desk/src/agent_launch/adapter.rs`, hướng dẫn ở mục Desk của [kiến trúc](../architecture/overview.md) |
| Mỗi CLI khai báo riêng tuỳ chọn khởi chạy, cách hỏi model, tiếp tục phiên, nhận server MCP, tệp cấu hình MCP và hook trạng thái | `Adapter` trong cùng tệp |
| Hoạt động và hội thoại được chuẩn hoá, không phụ thuộc định dạng của hãng | `src/agent_protocol.rs` |
| Cấu hình agent tách khỏi vòng đời phiên | `desk/src/agents/registry.rs`, `desk/src/agents/supervisor.rs` |
| Adapter khai báo độc lập nguồn lịch sử phiên và nguồn thống kê token. Thống kê chỉ đọc nguồn đã bật | `desk/src/agent_launch/adapter.rs`, `src/past_sessions.rs`, `src/agent_usage.rs` |
| CLI, MCP và Desk dùng chung một lõi | `src/lib.rs` |

FLOW MCP trong Desk đã đọc được thay đổi chưa commit của từng worktree theo quyền của repo gốc (REQ-046). [Phép thử trên hai worktree](roadmap.md#gọi-công-cụ-và-tiếp-tục-phiên-mcp-trên-hai-worktree-27122026) xác minh hai SDK, Codex và Claude Code gọi được cả ba công cụ. Hai CLI tiếp tục đúng ID phiên. Claude Code dùng máy chủ model giả lập trên máy. Phép thử chưa đánh giá khả năng model tự chọn công cụ.

Còn là hướng đi:

- Mọi agent đều có adapter. Hiện mới có một số; chương trình chưa có adapter chạy được khi người dùng tự khai báo, nhưng thiếu hook, lựa chọn model, MCP dùng chung, lịch sử phiên và logo. Danh sách ở [README](../../README.vi.md).
- Lịch sử phiên và thống kê token vẫn có bộ đọc riêng.
- Agent tự nhận việc từ bản bàn giao (M5).

## Hai dự án

| | FLOW (repo này) | FLOW Harness |
|---|---|---|
| Vai trò | Chạy agent trong worktree, tìm mã, chia sẻ ngữ cảnh, chạy model tại máy | Quy trình, luật, plan, ghi nhớ cho agent |
| Lệnh | `flow-local` | `flow` |
| Công nghệ | Rust | JavaScript, không phụ thuộc npm |
| Quan hệ | Đọc từ Harness nếu có | Không cần biết FLOW |

Repo Harness trước đây mang tên FLOW, nay là `baodhg/FLOW-Harness`. Tài liệu cũ nhắc `baodhg/FLOW` hoặc `flow-local` cần hiểu theo bảng này.

## Hiện có gì

Bản 0.1 gồm Desk và `flow-local`. Desk chạy agent trong worktree, có terminal, soát diff, stage và commit theo từng agent, hộp tin, lịch sử phiên, server MCP dùng chung và khung Hỏi mã dùng model tại máy. `flow-local` chỉ đọc mã qua `mcp`, `ask`, `doctor`, `search`, `find`, `context`, `bench`, `repos`, `diff`. Lệnh `mcp-access` quản lý quyền cá nhân, `handoff` giữ bản bàn giao. Lõi chưa sửa mã; agent chạy trong Desk sửa được theo quyền người dùng cấp. `ask` đã qua cổng M2 ngày 2026-12-26, model mặc định đã chọn theo số đo thật (xem [lộ trình](roadmap.md)).

## Không làm lúc này

- Viết mã tích hợp riêng cho từng sản phẩm. Lõi truy xuất vẫn tách được để dùng lại (REQ-006).
- Dịch vụ trên mây, tài khoản, đồng bộ nhiều máy.
- Tự huấn luyện model từ đầu.
- Gợi ý khi gõ (REQ-003).

## Điều còn mở

| Câu hỏi | Ảnh hưởng | Cần chốt trước |
|---|---|---|
| Tên công khai; tên lệnh `flow` trùng công cụ Flow của Facebook | Khả năng tìm thấy, tên gói khi phát hành | Khi giới thiệu rộng |
