# ADR-0002: Một binary Rust, chưa có Python

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-007, REQ-009

## Bối cảnh

Người dùng loại TypeScript cho lõi local. Trao đổi gốc đề xuất Rust kèm Python.

## Quyết định

Chỉ dùng Rust, một crate gồm thư viện và CLI. Model chạy ở tiến trình riêng.

## Hệ quả

Dễ cài và dễ kiểm. Xem lại khi cần fine-tune hoặc reranker chỉ có ở Python. Chỉ tách crate khi có bên thứ hai dùng lại.
