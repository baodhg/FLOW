# Từ điển thư mục

Mỗi thư mục một trách nhiệm, mỗi tệp một việc. Thêm, đổi tên hay xoá thư mục hoặc tệp thì sửa tài liệu này trong cùng PR; `tests/docs.rs` báo lỗi khi lệch với thực tế.

```
FLOW/
├── src/                  lõi và CLI
├── tests/                hành vi nhìn từ bên ngoài
├── evals/                câu hỏi có đáp án để chấm model
├── docs/
│   ├── product/          làm gì, cho ai, theo thứ tự nào
│   ├── requirements/     yêu cầu và ai đã chốt
│   ├── architecture/     ghép với nhau thế nào
│   ├── decisions/        vì sao chọn như vậy
│   ├── schemas/          JSON Schema sinh từ mã
│   └── sources/          tài liệu gốc đã đọc
└── .github/              kiểm tra tự động, mẫu issue và PR
```

## Thư mục

| Thư mục | Chứa | Không chứa | Tên tệp |
|---|---|---|---|
| `src/` | Mã chạy trong sản phẩm, một module mỗi tệp | Script tạm, dữ liệu mẫu, mã riêng cho sản phẩm khác | Danh từ tiếng Anh, `snake_case.rs` |
| `tests/` | Test hành vi qua API công khai hoặc binary thật | Test hàm nội bộ, dữ liệu từ dự án riêng tư | Theo module hoặc phần được kiểm |
| `evals/` | Câu hỏi, đáp án, commit của repo công khai được hỏi | Mã chấm, kết quả chạy, dữ liệu riêng tư | Tên lệnh được chấm, `.json` |
| `docs/` | Mục lục tài liệu | Nội dung chi tiết | `README.md` |
| `docs/product/` | Phạm vi, lộ trình, thiết kế giao diện, từ điển, người đóng góp | Cách cài đặt bên trong | `kebab-case.md` |
| `docs/requirements/` | Một sổ yêu cầu | Lý do kỹ thuật, tiến độ hằng ngày | `registry.yaml` |
| `docs/architecture/` | Cấu trúc, hợp đồng, an toàn đang áp dụng | Lịch sử thay đổi, phương án đã bỏ | `kebab-case.md` |
| `docs/decisions/` | Mỗi quyết định một tệp | Hướng dẫn sử dụng | `ADR-<bốn số>-<tên tiếng Anh>.md` |
| `docs/schemas/` | Schema sinh từ mã | Tệp sửa tay | Tên lệnh, `.json` |
| `docs/sources/` | Tóm tắt tài liệu gốc, kèm ngày đọc | Yêu cầu hiện hành, bản chép nguyên văn | `<ngày>-<tên tiếng Anh>.md` |
| `.github/` | Mẫu PR | Tài liệu dài | Tên do GitHub quy định |
| `.github/ISSUE_TEMPLATE/` | Mẫu issue, tiếng Anh | Câu hỏi buộc lộ mã riêng tư | `snake_case.yml` |
| `.github/workflows/` | Quy trình CI | Bí mật, logic không chạy được trên máy | Tên việc, `.yml` |

`target/` là kết quả biên dịch, không đưa vào git.

## Tệp ở gốc

| Tệp | Việc |
|---|---|
| `README.md` | Trang đầu cho người dùng: FLOW là gì, chạy thử |
| `CONTRIBUTING.md` | Hướng dẫn đóng góp, tiếng Anh |
| `SECURITY.md` | Cách báo lỗ hổng, tiếng Anh |
| `Cargo.toml` | Phiên bản, thư viện, luật lint |
| `Cargo.lock` | Khoá phiên bản thư viện; mọi kiểm tra chạy với `--locked` |
| `clippy.toml` | Ngoại lệ lint cho test |
| `LICENSE-MIT` | Giấy phép MIT |
| `LICENSE-APACHE` | Giấy phép Apache-2.0 |
| `.gitignore` | Tệp không đưa vào git |

Tệp chỉ dẫn cho công cụ AI cũng nằm ở gốc và là nơi duy nhất ghi quy tắc làm việc trong repo.

## Mã nguồn

| Tệp | Việc |
|---|---|
| `src/main.rs` | Đọc tham số, in kết quả, chọn mã thoát |
| `src/commands.rs` | Tham số và phần soạn kết quả của từng lệnh |
| `src/scope.rs` | Nhận diện phạm vi hàm trong mã đã lọc |
| `src/ask.rs` | Hỏi model, khai báo các mã lý do loại ý, kiểm khoảng dòng và lấy nguyên văn từ đoạn mã đã đưa |
| `src/lib.rs` | Khai báo các module của lõi |
| `src/error.rs` | Mã lỗi, mã thoát, gợi ý |
| `src/output.rs` | Lớp bọc JSON, metadata, cảnh báo cả khi trích dẫn bị loại, sinh schema |
| `src/page.rs` | Con trỏ và thông tin trang |
| `src/workspace.rs` | Quét repo, bỏ tệp nhạy cảm, che dòng giống bí mật |
| `src/text.rs` | Bỏ dấu, tách tên định danh, ước lượng số token |
| `src/definitions.rs` | Kèm dòng định nghĩa của hằng số được nhắc trong đoạn tìm thấy |
| `src/search.rs` | Cắt đoạn và xếp hạng BM25 |
| `src/harness.rs` | Đọc luật, plan, ghi nhớ từ FLOW Harness |
| `src/context.rs` | Ghép luật và mã trong ngân sách token |
| `src/retrieval.rs` | Kết hợp truy vấn gốc và truy vấn model, xếp hạng đoạn mã cho hỏi đáp |
| `src/runtime.rs` | Gọi máy chủ model trên loopback |
| `src/bench.rs` | Đo tốc độ model bằng mã thật |
| `src/machine.rs` | Đọc chip, RAM, swap, runtime đã cài |
| `src/process.rs` | Chạy chương trình khác có giới hạn thời gian |

## Test

| Tệp | Giữ điều gì |
|---|---|
| `tests/definitions.rs` | Hằng số được nhắc phải kèm đúng dòng định nghĩa |
| `tests/search.rs` | Tìm đúng, không lộ bí mật, không ra ngoài repo |
| `tests/context.rs` | Không vượt ngân sách, không mất luật critical |
| `tests/harness.rs` | Phân biệt đúng các trạng thái của Harness |
| `tests/bench.rs` | Số đo đúng, chỉ gọi loopback |
| `tests/process.rs` | Chương trình treo bị dừng đúng hạn |
| `tests/cli.rs` | Binary thật: response, lỗi, phân trang, log |
| `tests/ask.rs` | Trích dẫn bịa bị loại, trích dẫn đúng có số dòng thật |
| `tests/ask_eval.rs` | Chấm `evals/ask.json` bằng model thật; chỉ chạy khi gọi |
| `tests/schemas.rs` | JSON Schema trong tài liệu khớp với mã |
| `tests/docs.rs` | Tài liệu khớp với nhau và với mã |

## Bộ đo

| Tệp | Nội dung |
|---|---|
| `evals/ask.json` | 30 câu hỏi cho `ask`, gồm cả câu không có đáp án |

## Tài liệu

| Tệp | Nội dung |
|---|---|
| `docs/README.md` | Mục lục và cách đọc |
| `docs/product/overview.md` | FLOW là gì, phạm vi |
| `docs/product/roadmap.md` | Các mốc và cổng đo |
| `docs/product/contributors.md` | Kế hoạch thu hút người đóng góp |
| `docs/product/design.md` | Bố cục, thao tác, màu, chữ, chuyển động |
| `docs/product/dictionary.md` | Thuật ngữ và các trường dữ liệu |
| `docs/requirements/registry.yaml` | Sổ yêu cầu |
| `docs/architecture/overview.md` | Các phần và bất biến |
| `docs/architecture/structure.md` | Tệp này |
| `docs/architecture/output-contract.md` | Chuẩn response, phân trang, metadata, lỗi, log |
| `docs/architecture/security.md` | Ranh giới tin cậy và giới hạn an toàn |
| `docs/schemas/ask.json` | Schema của `ask --json` |
| `docs/schemas/bench.json` | Schema của `bench --json` |
| `docs/schemas/context.json` | Schema của `context --json` |
| `docs/schemas/doctor.json` | Schema của `doctor --json` |
| `docs/schemas/search.json` | Schema của `search --json` |
| `docs/schemas/error.json` | Schema của mọi lỗi |
| `docs/decisions/README.md` | Sổ quyết định |
| `docs/decisions/ADR-*.md` | Mỗi quyết định một tệp |
| `docs/sources/2026-12-23-chatgpt.md` | Tóm tắt trao đổi gốc |

## GitHub

| Tệp | Việc |
|---|---|
| `.github/workflows/ci.yml` | fmt, clippy, test trên macOS và Ubuntu |
| `.github/pull_request_template.md` | Mẫu PR |
| `.github/ISSUE_TEMPLATE/bug_report.yml` | Mẫu báo lỗi |
| `.github/ISSUE_TEMPLATE/feature_request.yml` | Mẫu đề xuất tính năng |
| `.github/ISSUE_TEMPLATE/config.yml` | Dẫn báo lỗ hổng sang kênh riêng |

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
