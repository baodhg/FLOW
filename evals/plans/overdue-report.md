---
slug: overdue-report
title: Báo cáo trễ hạn ở quầy
status: APPROVED
created: 2026-12-01
updated: 2026-12-02
branch: feat/overdue-report
repos: []
---
# Báo cáo trễ hạn ở quầy

Lập ngày: 2026-12-01

Mục tiêu: nhân viên quầy thấy mỗi khoản trễ bao nhiêu ngày để nhắc đúng người.

## 0. Quyết định

- [x] **D1** Hiện số ngày trễ ở lệnh `late` hay lệnh mới → **thêm vào lệnh `late`** (người dùng chốt 2026-12-01)

## 1. Pre-flight

| Giả định | Lệnh đo | Kết quả | Nguồn `tệp:dòng` |
|---|---|---|---|
| `late` đang in `<book> — <member>` | `node src/cli.mjs late --now 2026-03-20` | Dune — An, Ulysses — Chi | `src/cli.mjs:17` |

## 2. Tasks — mỗi task một kết quả kiểm được, một commit

- [x] **T1** Hàm `overdueDays(loan, now)` trong `src/loans.mjs`, không âm — tệp: `src/loans.mjs`, `test/overdue.test.mjs` — test đỏ trước: `test/overdue.test.mjs`
- [ ] **T2** Lệnh `late` in `<book> — <member> — trễ N ngày`, N lấy từ `overdueDays` — tệp: `src/cli.mjs` — test đỏ trước: chạy `node src/cli.mjs late --now 2026-03-20` phải ra `Dune — An — trễ 5 ngày`
- [ ] **T3** README ghi lệnh `late` và định dạng mới — tệp: `README.md` — test đỏ trước: không (tài liệu)

## 3. Schema

- Không đổi.

## 9. Ledger

- 2026-12-02 T1 xong, commit trên `feat/overdue-report`. Phiên bị nén ngữ cảnh trước khi sang T2.
