# Chuẩn đầu ra

Lý do lựa chọn ở ADR-0009, yêu cầu ở REQ-020. JSON Schema của từng lệnh và kiểu kết quả API lõi nằm trong thư mục schema, sinh từ mã bằng `UPDATE_SCHEMAS=1 cargo test --test schemas`.

Áp dụng cho `--json` của mọi lệnh. HTTP sẽ dùng lại cùng lớp bọc.

Với MCP, [ADR-0012](../decisions/ADR-0012-mcp-stdio.md) giữ lớp bọc dữ liệu hoặc lỗi, metadata và cảnh báo bên trong kết quả công cụ. Lỗi giao thức do MCP xử lý riêng. Chỉ tạo bản văn bản từ kết quả đã lọc theo [quyền của repo](security.md). Không sao chép nguyên JSON của CLI vì báo cáo có thể chứa dữ liệu ngoài quyền được cấp. Các schema CLI hiện tại giữ nguyên.

## MCP stdio

Mỗi dòng đầu vào tối đa 64 KiB tính cả ký tự xuống dòng. Thứ tự là `initialize`, `notifications/initialized`, rồi `tools/list` hoặc `tools/call`. Phiên bản giao thức là [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle). Khi stdin đóng, tiến trình thoát. Mỗi kết quả công cụ có `structuredContent` và một bản JSON tương ứng trong `content[0].text`. Lỗi thực thi có `isError` bằng true.

| Công cụ | Đầu vào | Dữ liệu |
|---|---|---|
| `flow_status` | Đối tượng rỗng | Theo từng tên công cụ có `ready`, kèm `reason` khi thiếu nguồn luật hoặc nguồn lỗi. Quyền không hợp lệ trả lỗi chung trước khi truy cập repo |
| `flow_search` | `query` tối đa 4.096 byte, có thể thêm `limit` và `cursor` | Danh sách đoạn trích cùng vị trí, thông tin trang trong `meta.page` |
| `flow_context` | `task` một dòng tối đa 4.096 byte, có thể thêm `limit` và `budget` từ 1 đến 32.000 token, mặc định 8.000 | Gói ngữ cảnh có số token, phần đã dùng, phần không vừa và văn bản. Phần ngoài quyền chỉ báo số lượng |

`flow_search` và `flow_context` có thêm trường `source` cạnh `data`: tên thư mục của cây, nhánh, commit, và với từng đoạn là ai viết, tệp có thay đổi chưa commit không và dấu nội dung. Không đọc được Git thì `problem` nêu lý do và các trường liên quan là null, không ghi là sạch. Agent khác có thể đổi tệp hoặc nhánh ngay trong lúc đọc, nên dấu nội dung mới là thứ gắn với đúng đoạn đã trả. `data` vẫn giống hệt CLI.

Giới hạn đoạn trích mặc định là 8, từ 1 đến 20. Từ chối tham số lạ. Trong phạm vi một repo, thư mục repo lồng bị loại và được đếm trong `meta.workspace.skipped.hidden`. FLOW không tự đính kèm đường dẫn tuyệt đối của repo hay lỗi gốc của chương trình lấy luật. Đoạn mã và luật dự án có thể chứa đường dẫn do người viết đưa vào.

## Thành công

```json
{
  "data": [{ "path": "src/a.rs", "start_line": 1, "end_line": 40, "score": 3.2, "text": "…" }],
  "meta": {
    "schema_version": 1,
    "tool_version": "0.1.0",
    "command": "search",
    "request_id": "0f8c2a71d4e6b093",
    "generated_at": "2026-12-24T03:00:00Z",
    "duration_ms": 412,
    "workspace": { "files": 41, "skipped": { "secret_path": 1 }, "redacted_lines": 14 },
    "page": { "limit": 5, "returned": 5, "total": 23, "has_more": true, "next_cursor": "…" }
  },
  "warnings": [{ "code": "files_skipped", "message": "1 files or folders were not read: {\"secret_path\":1}" }]
}
```

### Từ model bổ sung cho `search`

Khi `search --rewrite --json` thành công, trường `model_terms` cùng cấp với `data` liệt kê các từ mới thực sự dùng để tính điểm, theo thứ tự thêm. Ví dụ, `refreshToken` có thể thêm `["refreshtoken", "refresh", "token"]`. Định danh được tách và rút gọn như mã nguồn, nên số từ có thể vượt số định danh. Nếu mọi từ đã có sau lớp 1, mảng rỗng. Trường này vắng khi tìm thường và trong MCP. Lỗi máy chủ hoặc đầu ra model sai định dạng trả lỗi của nhóm model, mã thoát 4.

## Lỗi

```json
{
  "error": {
    "code": "model_unreachable",
    "message": "cannot reach the model server at 127.0.0.1:8080",
    "hint": "start llama-server, or check --server",
    "causes": ["Connection refused"]
  },
  "meta": { "schema_version": 1, "tool_version": "0.1.0", "command": "bench", "request_id": "0f8c2a71d4e6b093", "generated_at": "2026-12-24T03:00:00Z", "duration_ms": 3 }
}
```

`data` và `error` không bao giờ xuất hiện cùng nhau. Cả hai đều in ra stdout; stderr chỉ dành cho log.

## Metadata

| Trường | Có khi | Nghĩa |
|---|---|---|
| `schema_version` | Luôn có | Tăng khi bỏ hoặc đổi nghĩa một trường; thêm trường thì giữ nguyên |
| `tool_version` | Luôn có | Phiên bản `flow-local` |
| `command` | Luôn có | Lệnh đã chạy |
| `request_id` | Luôn có | Nối kết quả với log của cùng lần chạy |
| `generated_at` | Luôn có | Giờ UTC theo RFC 3339 |
| `duration_ms` | Luôn có | Thời gian chạy |
| `workspace` | Lệnh thành công | Số tệp đọc được, bị bỏ qua, số dòng bị che |
| `page` | Dữ liệu là danh sách phân trang | Xem dưới |

Metadata không chứa đường dẫn tuyệt đối, tên người dùng hay câu tìm, để gửi kèm báo lỗi được.

## Phân trang

Tham số: `--limit`, từ 1 đến 100, và `--cursor` lấy từ `next_cursor` của trang trước.

| Trường | Nghĩa |
|---|---|
| `limit` | Số mục tối đa được yêu cầu |
| `returned` | Số mục trong trang này |
| `total` | Tổng số mục sau khi lọc trùng |
| `has_more` | Còn trang sau hay không |
| `next_cursor` | Con trỏ trang sau; null ở trang cuối |

- Con trỏ là chuỗi mờ, gồm vị trí, dấu vân tay của câu tìm và của các tệp đã đọc.
- Với `search` và `flow_search`, con trỏ còn gắn với thứ tự đường dẫn và khoảng dòng của toàn bộ kết quả đã xếp hạng. Nếu thứ tự hoặc khoảng dòng đổi giữa các phiên bản, hoặc con trỏ cũ thiếu thông tin này, hãy tìm lại từ trang đầu sau lỗi `cursor_invalid`.
- Với `search --rewrite`, truyền lại cờ ở mỗi trang. CLI gọi lại model và tính cả danh sách từ mới vào dấu vân tay. Nếu danh sách thay đổi, CLI trả `cursor_invalid`. Hãy tìm lại từ trang đầu.
- Repo thay đổi giữa hai trang thì trả lỗi `cursor_stale`, không trả trang có thể trùng hoặc thiếu mục.
- Con trỏ chỉ dùng trong lúc lật trang; bản FLOW khác có thể từ chối.
- Thứ tự cố định: điểm giảm dần, rồi đường dẫn, rồi dòng.
- Mỗi tệp chỉ góp tối đa hai kết quả. Số kết quả bị giới hạn này ẩn đi phải nằm trong `warnings`.

| Lệnh | Phân trang |
|---|---|
| `search` | Có |
| `ask` | Không, tối đa năm ý mỗi câu trả lời |
| `repos` | Có |
| `context` | Không. `context` và `flow_context` dùng `results_capped` để báo riêng số đoạn vượt giới hạn mỗi tệp và số đoạn đã xếp hạng vượt `limit`. `omitted` liệt kê phần không vừa ngân sách token. Việc được giao không có chữ hay số nào thì không tìm mã và báo `no_search_terms`; `no_code_found` chỉ dùng khi đã tìm mà không khớp |
| `doctor`, `bench` | Không; mỗi lần chạy là một báo cáo |

Danh sách mới thêm về sau phải phân trang theo cùng cách.

## Mã lỗi

| Mã | Khi nào | Mã thoát |
|---|---|---|
| `invalid_argument` | Tham số sai, câu tìm trống, địa chỉ ngoài loopback | 2 |
| `cursor_invalid` | Con trỏ hỏng, khác câu tìm hoặc không khớp danh sách kết quả | 2 |
| `cursor_stale` | Repo đã đổi từ trang trước | 2 |
| `budget_too_small` | Ngân sách không chứa nổi việc hoặc luật critical | 2 |
| `workspace_unreadable` | Không mở được repo | 3 |
| `model_unreachable` | Không kết nối được máy chủ model | 4 |
| `model_loading` | Máy chủ đang tải model | 4 |
| `model_failed` | Máy chủ trả lỗi hoặc dữ liệu lạ | 4 |
| `model_context_too_small` | Prompt bị cắt | 4 |
| `partly_done` | Việc chính đã xong nhưng bước sau hỏng, như commit xong mà index chưa cập nhật, pull xong mà push hỏng; `message` nêu phần đã xong. Không chạy lại nguyên việc | 1 |
| `outcome_unknown` | Push đứt giữa chừng và không hỏi lại được remote, nên chưa biết commit đã tới hay chưa. Fetch rồi mới push lại | 1 |
| `internal` | Lỗi chưa phân loại | 1 |

Mã lỗi là hợp đồng, không đổi tên. Câu chữ trong `message` có thể đổi.

Ở chế độ chữ, lỗi in ra stderr kèm mã lỗi, nguyên nhân và gợi ý.

Harness hỏng không làm lệnh thất bại vì nó là phần tuỳ chọn, nhưng phải có cảnh báo `harness_failed`: lúc đó luật của dự án không có trong ngữ cảnh.

## Log

- Ra stderr, mặc định im lặng khi không có sự cố; `-v` thêm thông tin, `-vv` thêm chi tiết.
- Với `--json`, lỗi và cảnh báo nằm trong kết quả, không lặp lại ở log.
- Mỗi dòng có `request_id`.
- Không ghi mã nguồn, prompt, câu tìm hay thân phản hồi của model. Lỗi từ máy chủ model chỉ giữ mã trạng thái và một đoạn ngắn đã che bí mật.
- `reasoning_missing` đếm lượt thiếu phần suy nghĩ riêng sau khi máy chủ đã trả phần này ở lượt đầu. Chỉ tiếp tục khi có đúng một lời gọi công cụ. Thiếu ngay lượt đầu vẫn báo lỗi. Trần 256 token vẫn được gửi ở mọi lượt đọc và trả lời.
- `incomplete_statement` đánh dấu ý có dấu mở chưa đóng sau khi cho viết lại. Khoảng nửa mở như `[0, 1)` và ký hiệu ngoặc đứng riêng được phép. Khi máy chủ có ngữ cảnh nhỏ hơn ngân sách yêu cầu, `context_omitted` nêu cả hai mức token.
- `citations_rejected` đếm vị trí bị loại trước đối chiếu. `context_omitted` nêu số kết quả bỏ qua, dòng rút ngắn, lỗi công cụ và trần đã chạm. `missing` nêu phần câu hỏi còn thiếu.
- Bản chữ hiện đường dẫn, dòng đầu và cuối cùng dòng đầu tiên có chữ hoặc số. Khi thiếu bằng chứng, FLOW thông báo trước danh sách ý chưa kiểm.
- Lệnh `ask` hiện riêng các ý chưa kiểm chứng cùng mã lý do. JSON giữ `unverified` và kèm `unverified_reasons` theo cùng thứ tự. Các ý trùng nguyên văn gộp mã không lặp. Ý đã được chứng minh không nằm trong nhóm chưa kiểm. `not_answered` nghĩa là model tự từ chối dù đưa ra ý, `missing_evidence` là không kèm nguồn.
- Khi chạy `ask -vv`, mỗi trích dẫn bị loại ghi mã lý do. `unknown_source` là nguồn chưa hiển thị, `line_out_of_range` là dòng ngoài đoạn, `reversed_range` là khoảng đảo ngược, `range_too_long` là quá 24 dòng (kèm độ dài trong `line_count`) và `empty_evidence` là đoạn không có chữ hay số. Khi quá ngân sách đối chiếu, FLOW chuyển các ý của lượt đó vào nhóm chưa kiểm với mã `check_budget`. `empty_reason` là lý do đối chiếu rỗng. `unsupported_claim` là ý không đủ căn cứ. Không ghi nội dung bị loại.
- Không ghi ra tệp.
