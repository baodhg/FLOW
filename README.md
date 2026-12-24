# FLOW

*English: [contributing guide](CONTRIBUTING.md) · [security policy](SECURITY.md)*

Trợ lý lập trình chạy trên chính máy của bạn: hiểu codebase, tôn trọng luật của dự án, không gửi mã nguồn ra ngoài.

> Giai đoạn nền (0.1). Hiện chỉ đọc: tìm mã, ghép ngữ cảnh và đo model. Chưa có hỏi đáp bằng model và chưa tự sửa mã.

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
| `doctor` | Phần cứng, runtime model, FLOW Harness và số tệp đọc được |
| `search` | Tìm mã theo từ khoá, tên định danh hay câu hỏi, trả `tệp:dòng` |
| `context` | Ghép luật dự án với mã liên quan trong một ngân sách token |
| `bench` | Đo `llama-server` đang chạy bằng prompt lấy từ mã thật |
| `repos <dir>` | Liệt kê repo và worktree theo độ sâu giới hạn, kèm trạng thái git |
| `diff <worktree>` | Đọc diff so với nhánh worktree gốc, che dòng giống bí mật |

Thêm `--json` để công cụ khác đọc, theo [một chuẩn chung](docs/architecture/output-contract.md) cho dữ liệu, lỗi và phân trang. Thêm `-v` để xem log.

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
