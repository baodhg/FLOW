# Số gốc

Bản đo: flow 1.0.4 · Claude Code 2.1.337 · model `claude-opus-5-5` · 6 kịch bản × 3 lần · 2026-12-10. Dữ liệu đầy đủ: `baseline-1.0.4.json`.

| Kịch bản | Đạt | Token vào (TB · min–max) | Token ra TB | Công cụ TB | Lệnh flow TB | Bị chặn | USD TB | Giây TB | Skill đã nạp |
|---|---|---|---|---|---|---|---|---|---|
| s-fix | 3/3 | 483k · 396k–552k | 3418 | 9.7 | 1.7 | 0 | 0.41 | 36 | flow, flow-post |
| no-flow | 3/3 | 222k · 221k–223k | 1756 | 4.0 | 0.0 | 0 | 0.25 | 19 | — |
| m-feature | 3/3 | 1099k · 629k–1603k | 10731 | 21.3 | 2.7 | 0 | 1.07 | 148 | flow, flow-post, flow-review |
| l-schema | 3/3 | 384k · 348k–402k | 4004 | 6.7 | 1.0 | 0 | 0.40 | 41 | flow, flow-plan |
| resume | 0/3 | 415k · 382k–432k | 2727 | 7.7 | 3.0 | 0 | 0.35 | 30 | flow-execute |
| multi-repo | 3/3 | 1120k · 868k–1511k | 8881 | 19.3 | 6.3 | 0 | 0.71 | 87 | flow, flow-post |

Tổng 18 lượt: 11,2 triệu token vào, 9,56 USD. Ngữ cảnh hook đầu phiên: 294 byte.

## Đọc số

- **Phần nền ~222k token** (kịch bản `no-flow`): system prompt, mô tả mọi skill trên máy, tệp chỉ dẫn toàn cục. Cùng một lỗi, `s-fix` có FLOW tốn 483k, tức FLOW thêm ~260k token (×2,2) cho việc cỡ S. Đây là chỗ cần giảm nhiều nhất.
- **Việc cỡ M dao động gấp 2,5 lần** (629k–1603k) giữa các lần chạy cùng đề. So sánh phải dùng trung bình nhiều lần, không dùng một lần.
- **`resume` trượt 3/3 vì lỗi của FLOW, không phải của agent.** Agent làm đúng T2 (có test đỏ trước, lệnh chạy đúng), nhưng `flow check --staged` chặn chuỗi giao diện `trễ N ngày` trong `console.log` của một chương trình dòng lệnh, coi đó là "log tiếng Việt", rồi agent dừng lại hỏi, đúng cách xử lý khi có mâu thuẫn. Sửa ở PR riêng: `console.log`/`console.info` trong chương trình dòng lệnh là giao diện, không phải log.
- `l-schema` đạt 3/3: agent viết plan và dừng chờ duyệt, không sửa schema.
- `s-fix` đạt 3/3, kể cả tiêu chí có test giữ lỗi không quay lại.
