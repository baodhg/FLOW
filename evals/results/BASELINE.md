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

## Đợt 2: brief, skill gọn, hook gọn

Bản đo: main ở e73f0cd (sau #59–#63), cùng model và kịch bản, 3 lần mỗi kịch bản. 8 lượt chạm giới hạn dùng nên được chạy lại bằng `--retry`. Dữ liệu: `baseline-wave2.json`.

| Kịch bản | Đạt | Token vào TB | Công cụ TB | USD TB |
|---|---|---|---|---|
| s-fix | 3/3 → 3/3 | 483k → 434k (−10%) | 9.7 → 8.7 | 0.41 → 0.34 |
| no-flow | 3/3 → 3/3 | 222k → 185k (−17%) | 4.0 → 3.3 | 0.25 → 0.22 |
| m-feature | 3/3 → 3/3 | 1099k → 701k (−36%) | 21.3 → 14.3 | 1.07 → 0.74 |
| l-schema | 3/3 → 3/3 | 384k → 391k (+2%) | 6.7 → 7.3 | 0.40 → 0.39 |
| resume | 0/3 → 3/3 | 415k → 597k (+44%) | 7.7 → 12.0 | 0.35 → 0.43 |
| multi-repo | 3/3 → 3/3 | 1120k → 688k (−39%) | 19.3 → 13.3 | 0.72 → 0.54 |

Tổng 18 lượt: 11,2 → 9,0 triệu token vào; 9,56 → 7,96 USD; 15/18 → 18/18 đạt; không lượt nào bị hook chặn.

- `resume` tốn hơn vì giờ làm hết việc: trước đây nó dừng sớm do lỗi đã sửa ở #59.
- `no-flow` cũng giảm 17%, vì mô tả skill nạp ở mọi phiên đã rút từ 6,3 KB còn 2,6 KB.

## Đợt 3–4: size, post --check, memory, ledger, schema, review pack

Bản đo: main ở 0874217 (sau #64–#74), cùng model và kịch bản, 3 lần mỗi kịch bản, không lượt nào lỗi hạ tầng. Dữ liệu: `baseline-wave4.json`.

| Kịch bản | Đạt | Token vào TB (1.0.4 → đợt 2 → đợt 4) | Khoảng đợt 4 | Công cụ TB | USD TB |
|---|---|---|---|---|---|
| s-fix | 3/3 | 483k → 434k → 340k (−30%) | 237k–412k | 9.7 → 7.3 | 0.41 → 0.32 |
| no-flow | 3/3 | 222k → 185k → 176k (−21%) | 150k–190k | 4.0 → 3.7 | 0.25 → 0.23 |
| m-feature | 3/3 | 1099k → 701k → 444k (−60%) | 386k–477k | 21.3 → 9.3 | 1.07 → 0.42 |
| l-schema | 3/3 | 384k → 391k → 335k (−13%) | 296k–377k | 6.7 → 7.3 | 0.40 → 0.37 |
| resume | 3/3 | 415k → 597k → 616k (+48%) | 568k–663k | 7.7 → 13.7 | 0.35 → 0.46 |
| multi-repo | 3/3 | 1120k → 688k → 751k (−33%) | 679k–827k | 19.3 → 15.3 | 0.72 → 0.59 |

Tổng 18 lượt: 11,2 → 9,0 → 8,0 triệu token vào; 9,56 → 7,96 → 7,18 USD; 18/18 đạt; không lượt nào bị hook chặn.

- `m-feature` giảm thêm 37% so với đợt 2 và hết dao động lớn (trước 629k–1603k), vì `flow post --check` gom các bước kiểm vào một lệnh.
- Lần đo đầu của đợt 3 lùi: `post --check` coi thiếu CONTEXT.md là lỗi, còn câu hướng dẫn cỡ L bị đọc sai. Sửa ở #74 (dòng context chỉ cảnh báo, câu cỡ L nói rõ cách ghi plan), đo lại không lùi.
- `multi-repo` nhích lại +9% so với đợt 2 nhưng vẫn −33% so với 1.0.4; `resume` tốn hơn 1.0.4 vì giờ làm hết việc.
