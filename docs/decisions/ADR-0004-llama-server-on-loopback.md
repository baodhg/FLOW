# ADR-0004: llama-server là runtime đầu tiên, chỉ trên loopback

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- Yêu cầu: REQ-001, REQ-002

## Bối cảnh

Các ứng viên là Ollama, llama.cpp và MLX. Số đo công khai trên máy Mac mâu thuẫn nhau, chưa có số cho M6.

## Quyết định

Bắt đầu với `llama-server`: trả số đo chi tiết cho từng yêu cầu. Từ chối mọi địa chỉ ngoài loopback.

## Hệ quả

Người dùng tự khởi động máy chủ model. Mốc M1 đo thêm runtime khác nếu llama.cpp không qua cổng.
