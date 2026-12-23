# ADR-0007: Mỗi mốc có cổng đo

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-002, REQ-004

## Bối cảnh

Trao đổi gốc có nhiều lộ trình khác nhau và đặt việc đánh giá gần cuối. Chưa ai biết model vừa máy có gọi công cụ đủ tin cậy không.

## Quyết định

Đo model trước, sau đó hỏi đáp chỉ đọc, rồi mới tới sửa mã. Không qua cổng thì đổi hướng.

## Hệ quả

Tính năng nhìn thấy được đến chậm hơn, đổi lại không xây tiếp trên giả định sai. Ngưỡng cụ thể ở lộ trình.
