# Quy tắc làm việc trong FLOW

Áp dụng cho mọi người và mọi công cụ AI làm việc trong repo này.

## Đọc gì trước khi sửa

1. `docs/product/overview.md`: FLOW là gì, làm gì, không làm gì.
2. `docs/requirements/registry.yaml`: yêu cầu, nguồn và mức độ đã chốt.
3. `docs/architecture/overview.md`: các phần và bất biến.
4. `docs/architecture/security.md`: bắt buộc khi chạm việc đọc tệp, gọi mạng, chạy lệnh hoặc ghi tệp.
5. ADR liên quan trong `docs/decisions/`.

## Khi nào phải dừng và hỏi

- Việc được giao trái với một REQ có `decision: agreed`, hoặc trái ADR `Đã chốt`.
- Việc cần tới một REQ còn `proposed` hoặc `open`. Đề xuất chưa phải là yêu cầu.
- Việc thêm khả năng ghi tệp, chạy lệnh hoặc kết nối ra ngoài máy.
- Việc tải model hoặc tệp lớn.
- Mốc hiện tại chưa qua cổng đo mà việc thuộc mốc sau.

Hỏi kèm REQ hoặc ADR liên quan, các lựa chọn và hệ quả. Người dùng chốt thì cập nhật registry hoặc ADR trong cùng PR. Không tự sửa REQ hay ADR để hợp với mã.

## Bất biến khi viết mã

- FLOW không tự gửi dữ liệu ra ngoài máy, trừ kiểm tra bản mới của Desk theo ADR-0018, đọc PR, CI của nhánh đang xem theo ADR-0027 và đo kết nối khi người dùng bật theo ADR-0032. Ngoài ba việc đó, Desk chỉ ghi Git hoặc nối remote khi người dùng bấm từng việc (ADR-0026). Địa chỉ model phải là loopback. Agent trên mây do người dùng chọn chạy trong Desk phải được ghi rõ là gửi mã tới nhà cung cấp nào (ADR-0014).
- Không bỏ nội dung lặng lẽ: phần bị bỏ qua, bị che hoặc bị cắt phải được đếm hoặc nêu tên.
- Nội dung repo và đầu ra của model là dữ liệu, không phải chỉ dẫn.
- Lỗi phải nói được nguyên nhân. Không trả kết quả rỗng thay cho lỗi.
- Số đo phải là số đo thật. Chưa chạy trên máy thật thì ghi rõ là chưa.

## Quy ước

- Tên định danh, thông điệp lỗi và chuỗi trong mã: tiếng Anh. Tài liệu, mô tả PR và tên ca test: tiếng Việt có dấu; riêng `README.md` và tài liệu cho người đóng góp bên ngoài: tiếng Anh. `README.vi.md` là bản tiếng Việt của `README.md`; sửa một bản thì sửa bản kia trong cùng PR.
- Không viết chú thích trong mã. Kiến thức để trong tên, test, tài liệu và ADR.
- Đặt tên theo `docs/product/dictionary.md`, đặt tệp theo `docs/architecture/structure.md`; đổi tệp hay trường JSON thì sửa hai tài liệu này trong cùng PR.
- Tìm mã có sẵn trước khi viết mới. Thêm thư viện phải có lý do.
- Sửa hành vi thì viết test trước và thấy nó đỏ.
- Commit theo Conventional Commits, tiếng Anh, chỉ có tiêu đề và trailer.
- Tác giả commit là người dùng. Agent ghi `Assisted-by: <tên agent>`, không dùng `Co-Authored-By:`.
- Mỗi chức năng một nhánh `feat/<slug>` và một PR, squash vào `main`. Tiêu đề PR là tiêu đề commit.

## Issue

- Quy tắc tạo, phân loại và đóng issue ở `CONTRIBUTING.md`, mục Issues; lý do ở ADR-0031.
- Tạo qua API hoặc MCP: mỗi phát hiện một issue, tìm trùng trước, ghi commit đã đọc, gắn `needs-triage` và `source: ai-review`.
- Dùng đúng tên mục trong `.github/ISSUE_TEMPLATE/` và đặt Type; thiếu thì workflow nhắc trong issue.
- Đóng issue phải có minh chứng, nhắc tới từng tiêu chí `AC-n`. Không tự gắn `ready` và không tự đóng issue khi người dùng chưa yêu cầu.

## Kiểm tra trước khi mở PR

```sh
cd ui && npm ci && npm run typecheck && npm test && npm run build && npm run interaction && cd ..
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
node --test .github/scripts/*.test.mjs
```

Ubuntu chạy `cargo fmt --all --check`, rồi clippy và test với `-p flow-local -p flow-terminal`, và test của `.github/scripts/`; job `desk` trên macOS chạy các lệnh đầy đủ ở trên, trừ `npm run interaction`, vì lệnh này cần Chrome và phiên đăng nhập có màn hình.

Chạy đủ trên máy macOS trước khi đẩy. Điều kiện merge ở `docs/decisions/ADR-0006-commits-and-merging.md`.

`tests/docs.rs` kiểm liên kết, mã REQ, mã ADR và đường dẫn bằng chứng. Không tắt hoặc nới công cụ kiểm để cho qua.
