# ADR-0001: Tên FLOW và hai repo tách biệt

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-008

## Bối cảnh

Tên tạm LocalCode trùng với dự án khác. Người dùng thích tên FLOW, vốn là tên cũ của FLOW Harness.

## Quyết định

Repo này là FLOW. FLOW Harness ở `baodhg/FLOW-Harness`. Binary tên `flow-local`, vì lệnh `flow` đã thuộc Harness.

## Hệ quả

Người dùng Harness không phải cài Rust. Tên binary là lựa chọn của agent, đổi được trước lần phát hành đầu.
