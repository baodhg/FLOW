# Cây thư mục

Mỗi tệp một việc. Thêm, đổi tên hay xoá tệp thì sửa bảng này trong cùng PR; `tests/docs.rs` báo lỗi khi bảng lệch với thư mục thật.

```
FLOW/
├── src/              lõi và CLI
├── tests/            hành vi nhìn từ bên ngoài
├── docs/
│   ├── product/      làm gì, cho ai, theo thứ tự nào
│   ├── requirements/ yêu cầu và ai đã chốt
│   ├── architecture/ ghép với nhau thế nào
│   ├── schemas/      JSON Schema sinh từ mã
│   ├── decisions/    vì sao chọn như vậy
│   └── sources/      tài liệu gốc đã đọc
└── .github/          kiểm tra tự động
```

## Mã nguồn

| Tệp | Việc |
|---|---|
| `src/main.rs` | Đọc tham số, gọi lõi, in kết quả |
| `src/lib.rs` | Khai báo các module của lõi |
| `src/error.rs` | Mã lỗi, mã thoát, gợi ý |
| `src/output.rs` | Lớp bọc JSON, metadata, cảnh báo, sinh schema |
| `src/page.rs` | Con trỏ và thông tin trang |
| `src/workspace.rs` | Quét repo, bỏ tệp nhạy cảm, che dòng giống bí mật |
| `src/text.rs` | Bỏ dấu, tách tên định danh, ước lượng số token |
| `src/search.rs` | Cắt đoạn và xếp hạng BM25 |
| `src/harness.rs` | Đọc luật, plan, ghi nhớ từ FLOW Harness |
| `src/context.rs` | Ghép luật và mã trong ngân sách token |
| `src/runtime.rs` | Gọi máy chủ model trên loopback |
| `src/bench.rs` | Đo tốc độ model bằng mã thật |
| `src/machine.rs` | Đọc chip, RAM, swap, runtime đã cài |
| `src/process.rs` | Chạy chương trình khác có giới hạn thời gian |

## Test

| Tệp | Giữ điều gì |
|---|---|
| `tests/search.rs` | Tìm đúng, không lộ bí mật, không ra ngoài repo |
| `tests/context.rs` | Không vượt ngân sách, không mất luật critical |
| `tests/harness.rs` | Phân biệt đúng các trạng thái của Harness |
| `tests/bench.rs` | Số đo đúng, chỉ gọi loopback |
| `tests/process.rs` | Chương trình treo bị dừng đúng hạn |
| `tests/cli.rs` | Binary thật: response, lỗi, phân trang, log |
| `tests/schemas.rs` | JSON Schema trong tài liệu khớp với mã |
| `tests/docs.rs` | Tài liệu khớp với nhau và với mã |

## Tài liệu

| Tệp | Nội dung |
|---|---|
| `docs/README.md` | Mục lục và cách đọc |
| `docs/product/overview.md` | FLOW là gì, phạm vi |
| `docs/product/roadmap.md` | Các mốc và cổng đo |
| `docs/product/contributors.md` | Kế hoạch thu hút người đóng góp |
| `docs/product/dictionary.md` | Thuật ngữ và các trường dữ liệu |
| `docs/requirements/registry.yaml` | Sổ yêu cầu |
| `docs/architecture/overview.md` | Các phần và bất biến |
| `docs/architecture/structure.md` | Tệp này |
| `docs/architecture/output-contract.md` | Chuẩn response, phân trang, metadata, lỗi, log |
| `docs/architecture/security.md` | Ranh giới tin cậy và giới hạn an toàn |
| `docs/schemas/bench.json` | Schema của `bench --json` |
| `docs/schemas/context.json` | Schema của `context --json` |
| `docs/schemas/doctor.json` | Schema của `doctor --json` |
| `docs/schemas/search.json` | Schema của `search --json` |
| `docs/schemas/error.json` | Schema của mọi lỗi |
| `docs/decisions/README.md` | Sổ quyết định |
| `docs/decisions/ADR-*.md` | Mỗi quyết định một tệp |
| `docs/sources/2026-12-23-chatgpt.md` | Tóm tắt trao đổi gốc |

## Tự động

| Tệp | Việc |
|---|---|
| `.github/workflows/ci.yml` | fmt, clippy, test trên macOS và Ubuntu |

## Đặt tệp mới ở đâu

| Cần thêm | Đặt ở |
|---|---|
| Khả năng của lõi | Một module trong `src/`, không in ra màn hình |
| Lệnh hoặc cách in | `src/main.rs` |
| Test hành vi | `tests/<tên module>.rs` |
| Test một hàm nội bộ | Ngay trong module đó |
| Yêu cầu, quyết định, thuật ngữ | Sổ yêu cầu, ADR mới, từ điển |
