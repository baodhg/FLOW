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

Thêm `--json` để công cụ khác đọc, theo [một chuẩn chung](docs/architecture/output-contract.md) cho dữ liệu, lỗi và phân trang. Thêm `-v` để xem log.

## Hỏi đáp

```sh
llama-server -m <model.gguf> --host 127.0.0.1 --ctx-size 34000 --port 8080 --parallel 1 --reasoning-budget 256 --reasoning-format deepseek
./target/release/flow-local ask "phiên đăng nhập hết hạn khi nào?" --repo ~/du-an
```

Dùng model hỗ trợ suy nghĩ và phiên bản máy chủ hỗ trợ trần theo yêu cầu (`reasoning_budget_tokens`) cùng trường riêng `reasoning_content`. Đã thử với Qwen3.5-9B-Q4_K_M và llama-server b13368. Mỗi lượt viết nháp có thêm tối đa 256 token suy nghĩ. Nếu máy chủ không trả phần này riêng hoặc vượt trần, FLOW báo lỗi.

FLOW có thể nhờ model tại máy mở rộng truy vấn và xếp hạng các đoạn mã theo câu hỏi. Sau khi kiểm tra vị trí từng trích dẫn, FLOW dùng một lượt riêng để đánh giá xem các dòng đó có hỗ trợ câu trả lời hay không. Các bước này làm tăng thời gian chờ. Mỗi ý kèm dòng mã làm bằng chứng. Mã tìm được không đủ để trả lời thì FLOW nói là không đủ. Dòng được dẫn luôn có thật, nhưng hãy đọc nó trước khi tin vào ý được viết.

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
