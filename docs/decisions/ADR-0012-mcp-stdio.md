# ADR-0012: Công cụ chỉ đọc qua MCP stdio

- Trạng thái: Đã chốt
- Ngày: 2026-12-24
- Yêu cầu: REQ-001, REQ-006, REQ-009, REQ-018, REQ-020

## Bối cảnh

Người dùng muốn chuyển giữa ứng dụng FLOW, agent và trình soạn thảo mà vẫn tìm được cùng đoạn mã và luật dự án. Một số agent dùng model trên mây. Kết quả trả cho tiến trình trên máy có thể được chuyển tiếp ra ngoài.

## Quyết định

Sau khi M2 qua cổng, thêm lệnh `flow-local mcp` theo [MCP stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports). Mỗi client mở một tiến trình con cho một repo do người dùng chọn. Tiến trình đọc từ stdin, chỉ ghi thông điệp MCP ra stdout và thoát khi stdin đóng. Không mở cổng mạng hoặc duy trì máy chủ nền.

| Công cụ dự kiến | Kết quả |
|---|---|
| `flow_search` | Đoạn mã và vị trí, phân trang theo ADR-0009 |
| `flow_context` | Ngữ cảnh theo quyền và ngân sách, kèm thông tin về phần bị bỏ qua |
| `flow_status` | Công cụ nào sẵn sàng và lý do nếu không dùng được |

Dùng chung lõi Rust với CLI. Áp dụng [quyền theo repo](../architecture/security.md) trước khi ghép ngữ cảnh và kiểm tra lại [đầu ra](../architecture/output-contract.md) trước khi trả. FLOW vẫn chạy offline và chỉ gọi model ở loopback. Chỉ người dùng mới được cho phép giao dữ liệu cho client có thể chuyển tiếp lên mây.

## Hệ quả

Mỗi client tốn thêm một tiến trình. Hai client không cần chia sẻ trạng thái hoặc cơ chế xác thực qua mạng. Nếu chi phí này ảnh hưởng đến máy đích, đo trước khi cân nhắc máy chủ dùng chung.

[Cổng M2.5](../product/roadmap.md) kiểm tra hai client độc lập. Hỏi model qua MCP để sau đợt đầu. Không cấp quyền đọc lịch sử trò chuyện, ghi tệp hay chạy lệnh tùy ý.

Ngày 2026-12-29, người dùng cho phép tiến trình MCP chạy Git chỉ đọc để nêu nhánh, commit và tệp chưa commit cho từng đoạn (REQ-051). Phạm vi lệnh ở [tài liệu an toàn](../architecture/security.md).
