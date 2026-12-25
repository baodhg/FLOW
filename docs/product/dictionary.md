# Từ điển

Một khái niệm dùng một tên ở mọi nơi. Cột "Trong mã" là tên bắt buộc khi đặt tên định danh.

Tên thư mục và tệp tra ở [từ điển thư mục](../architecture/structure.md).

## Thuật ngữ

| Tiếng Việt | Trong mã | Nghĩa |
|---|---|---|
| Không gian làm việc | `Workspace` | Các tệp đọc được của một repo, kèm số tệp bị bỏ qua và số dòng bị che |
| Tệp nguồn | `SourceFile` | Một tệp văn bản đã qua bộ lọc bí mật |
| Đoạn | `Chunk` | Tối đa 40 dòng liền nhau, là đơn vị được xếp hạng |
| Kết quả | `Hit` | Một đoạn khớp câu tìm, có đường dẫn và dòng |
| Bỏ qua | `skipped` | Cả tệp hoặc thư mục không được đọc, luôn có lý do |
| Che | `redacted` | Một dòng bị thay bằng `[redacted]` vì giống bí mật |
| Bị loại | `omitted` | Một phần không vừa ngân sách, được nêu tên |
| Gói ngữ cảnh | `ContextPack` | Văn bản đưa cho model: việc cần làm, luật, mã |
| Ngân sách | `budget` | Mặc định 8.000 token ước lượng cho `context`. Riêng `ask` dùng tối đa 32.000 token mỗi yêu cầu theo mặc định, gồm dự phòng sinh và giới hạn bởi ngữ cảnh máy chủ. Mỗi lần tìm BM25 trong `ask` mặc định lấy tám đoạn |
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

Dễ nhầm:

- **FLOW** là dự án này. **FLOW Harness** là dự án riêng về quy trình, lệnh của nó là `flow` (ADR-0001).
- **Bỏ qua** áp dụng cho tệp hoặc thư mục, **che** cho dòng, **bị loại** cho phần không vừa ngân sách.
- **Mốc** (M0 đến M5, gồm cả M2.5 giữa M2 và M3) là giai đoạn trong lộ trình. **Cổng** là số đo phải đạt để sang mốc sau.

## Trường dữ liệu

Mọi trường FLOW đang xuất ra JSON. `tests/docs.rs` báo lỗi khi bảng thiếu hoặc thừa trường so với mã. Lớp bọc chung cho các trường này nằm ở [chuẩn đầu ra](../architecture/output-contract.md).

### Tìm kiếm và ngữ cảnh

| Trường | Kiểu | Nghĩa |
|---|---|---|
| `Hit.path` | chuỗi | Đường dẫn tính từ gốc repo, dùng dấu `/` |
| `Hit.start_line` | số nguyên | Dòng đầu, đếm từ 1 |
| `Hit.end_line` | số nguyên | Dòng cuối, tính cả dòng này |
| `Hit.score` | số thực | Điểm khớp; chỉ so sánh trong cùng một câu tìm |
| `Hit.text` | chuỗi | Nội dung đoạn, đã che bí mật |
| `ContextPack.budget_tokens` | số nguyên | Ngân sách được yêu cầu |
| `ContextPack.used_tokens` | số nguyên | Số token ước lượng đã dùng |
| `ContextPack.included` | danh sách chuỗi | Tên các phần đã đưa vào |
| `ContextPack.omitted` | danh sách chuỗi | Tên các phần không vừa ngân sách |
| `ContextPack.text` | chuỗi | Văn bản hoàn chỉnh cho model |

### Lớp bọc chung

| Trường | Kiểu | Nghĩa |
|---|---|---|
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
| `Meta.tool_version` | chuỗi | Phiên bản `flow-local` |
| `Meta.command` | chuỗi | Lệnh đã chạy |
| `Meta.request_id` | chuỗi | Mã nối kết quả với log |
| `Meta.generated_at` | chuỗi | Giờ UTC theo RFC 3339 |
| `Meta.duration_ms` | số nguyên | Thời gian chạy, mili giây |
| `Meta.workspace` | `WorkspaceSummary`, có thể vắng | Có khi lệnh thành công |
| `Meta.page` | `Page`, có thể vắng | Có khi dữ liệu phân trang |
| `WorkspaceSummary.files` | số nguyên | Số tệp đọc được |
| `WorkspaceSummary.skipped` | bảng lý do và số lượng | Tệp và thư mục không đọc; thư mục đếm là một |
| `WorkspaceSummary.redacted_lines` | số nguyên | Số dòng đã che trong kho và dữ liệu Harness được đọc |
| `Page.limit` | số nguyên | Số mục tối đa được yêu cầu |
| `Page.returned` | số nguyên | Số mục trong trang này |
| `Page.total` | số nguyên | Tổng số mục |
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
| `Citation.quote` | chuỗi | FLOW lấy từ các dòng đã lọc trong đoạn đưa cho model |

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

### Giá trị cố định

| Nhóm | Giá trị |
|---|---|
| Lý do bỏ qua | `secret_path`, `hidden`, `build_directory`, `lock_or_minified`, `too_large`, `not_text`, `unreadable` |
| Mã cảnh báo | `files_skipped`, `lines_redacted`, `results_capped`, `context_omitted`, `no_code_found`, `harness_failed`, `statements_unverified`, `reasoning_missing`, `citations_rejected` |
| Trạng thái câu trả lời | `answered`, `insufficient` |
| Trạng thái máy chủ model | `ready`, `loading`, `unreachable`, `failed` |
| Trạng thái Harness | `missing`, `not_initialised`, `unsupported`, `failed`, `ready` |
