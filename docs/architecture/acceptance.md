# Nghiệm thu kiến trúc

Trang này ghi những bằng chứng cần có để nghiệm thu kiến trúc trên một commit. Trang không ghi kết quả; kết quả nằm trong bản ghi gắn với mã commit đầy đủ.

Phiên bản ma trận: 1, người dùng duyệt ngày 2027-01-02 ([#367](https://github.com/baodhg/FLOW/issues/367)).

Nghiệm thu này tách khỏi [Kiểm chứng sáu nền tảng](../product/roadmap.md#kiểm-chứng-sáu-nền-tảng) và không dùng để chuyển mốc M4, M5.

## Ma trận

Cột Bằng chứng nêu tệp test, tên phép kiểm, hoặc `attested:` với việc phải do người làm và xác nhận.

| Mã | Phạm vi | Bất biến | Nguồn | Chủ | Bằng chứng | Giới hạn đã nhận |
|---|---|---|---|---|---|---|
| S-1 | Hệ thống | Tệp trong phạm vi cho phép, bí mật không vào ngữ cảnh | REQ-014, REQ-018, ADR-0012 | `src/workspace.rs`, `src/mcp_access.rs` | `tests/workspace.rs`, `tests/mcp.rs` | Kho dữ liệu nội bộ và phần ghi Git có ranh giới riêng |
| S-2 | Hệ thống | Model chỉ chạy loopback; lõi gọi mạng và chạy lệnh qua đúng module (#363) | REQ-001, REQ-015, REQ-049 | `src/runtime.rs`, `src/process.rs` | `tests/cli.rs`, `tests/docs.rs` | Rà theo nguồn, không chặn lúc chạy |
| S-3 | Hệ thống | Phần bị loại được đếm hoặc nêu, nội dung repo là dữ liệu | REQ-013, REQ-014, REQ-015 | `src/context.rs` | `tests/context.rs`, `tests/ask.rs` | Phản ứng của model thật cần đánh giá riêng |
| S-4 | Hệ thống | Lõi dùng được khi thiếu FLOW Harness | REQ-013 | `src/harness.rs` | `tests/harness.rs` | Không |
| S-5 | Hệ thống | Bản đọc Git nhất quán khi có commit đồng thời (#362) | REQ-049, ADR-0026 | `src/git_write.rs` | `tests/git_write.rs` | Không khoá cây sau khi đọc xong |
| S-6 | Hệ thống | Phiên có một chủ, yêu cầu trễ của chủ cũ bị từ chối (#364) | ADR-0028 | `terminal/src/lib.rs` | `terminal/tests/host.rs`, `terminal/tests/terminal.rs` | Host bản cũ không cấp số lượt giữ |
| D-1 | Desk | Lệnh IPC khớp đăng ký, kiểu và quyền từng cửa sổ (#363) | REQ-023, ADR-0014 | `desk/src/commands.rs`, `desk/build.rs` | `tests/docs.rs`, `desk/tests/ipc.rs`, `typecheck` | So tên lệnh; kiểu dữ liệu do từng phía kiểm |
| D-2 | Desk | Cầu Web khi phát triển chỉ nghe loopback và kết thúc mọi yêu cầu đúng chủ (#364) | REQ-053, ADR-0030 | `web/src/page.rs` | `web/tests/page.rs`, `web/tests/server.rs`, `ui-tests` | Chưa thử Safari |
| D-3 | Desk | Agent và terminal sống qua lần thoát Desk, dọn sạch khi dừng (#364) | ADR-0028 | `desk/src/agents/supervisor.rs` | `desk/tests/terminals.rs`, `desk/tests/agents.rs` | Tiến trình còn sống không có nghĩa là nhà cung cấp đã trả lời xong |
| D-4 | Desk | Việc đọc bản ghi agent có trần mỗi nhịp (#365) | REQ-055 | `desk/src/agents/supervisor/running_model.rs` | `desk/src/lib.rs` | Phiên chưa dò xong hiện là chưa xác nhận |
| D-5 | Desk | Gói macOS dựng từ đúng commit chạy được các luồng chính (#366) | REQ-023, ADR-0014 | `desk/tauri.conf.json` | `ui-build`, `attested:packaged-app` | Chỉ dựng trên máy, không phát hành |
| D-6 | Desk | Chạy bền với agent thật, không mất đầu ra, không sót tiến trình (#366) | ADR-0028 | `terminal/src/lib.rs` | `attested:endurance` | 4 phiên, 100 chu kỳ, ít nhất 13 giờ; không gọi là 24 giờ |

## Cách chạy

Trên máy Mac, ở một cây sạch, với `SHA` là mã commit đầy đủ và `OUT` là thư mục ngoài repo:

```sh
node .github/scripts/acceptance.mjs run "$OUT/local.json"
node .github/scripts/acceptance.mjs github "$SHA" "$OUT/github.json"
node .github/scripts/acceptance.mjs check "$SHA" --issue 367 "$OUT"/*.json
```

- `run` chạy các lệnh trong [CONTRIBUTING](../../CONTRIBUTING.md), ghi mã thoát, số ca của từng tệp test, phiên bản công cụ và hệ điều hành. Phần test Rust chia hai nhóm crate chạy cùng lúc, đủ mọi crate.
- `github` đọc kết quả CI của commit và các issue `priority: high` đang mở. Lệnh này cần `gh` và mạng; `run` và `check` không gọi GitHub.
- `check` đọc ma trận từ chính commit ứng viên, in bảng điểm và thoát 1 khi chưa đủ. CI không chạy ba lệnh này, chỉ chạy test của chúng.

Việc do người làm ghi thành một tệp riêng. `result` là `pass`, `fail` hoặc `incomplete`:

```json
{
  "kind": "attested",
  "sha": "<mã commit đầy đủ>",
  "attestations": [
    { "id": "packaged-app", "result": "incomplete", "by": "<tên đăng nhập>", "at": "2027-01-02", "evidence": "<đường dẫn hoặc mã băm của gói>" }
  ]
}
```

## Khi nào chưa đạt

- Có bản ghi của commit khác, của cây còn sửa dở, hoặc bản ghi trên máy không phải macOS.
- Thiếu một phép kiểm, có phép kiểm đỏ, hoặc tệp test không có ca nào chạy.
- Một lượt đỏ trên cùng commit vẫn tính là đỏ dù lượt sau xanh. Lý do phải được tìm ra; sửa mã thì commit đổi và chạy lại.
- Việc do người làm thiếu tên, ngày, bằng chứng hoặc còn `incomplete`.
- Còn issue `priority: high` đang mở, trừ issue nghiệm thu nêu ở `--issue`.

Theo [ADR-0006](../decisions/ADR-0006-commits-and-merging.md), CI Ubuntu phải xanh và lượt macOS đầy đủ chạy trên máy. Job macOS của GitHub chỉ để tham khảo: bảng điểm luôn nêu kết quả, kể cả khi bị huỷ hoặc không có, và không tính là đã qua.

Đủ bằng chứng chưa phải là nghiệm thu. Người dùng xem bảng điểm rồi quyết định. Công cụ không kiểm được nội dung bản xác nhận của người có đúng sự thật hay không, và tệp bản ghi có thể bị sửa tay.
