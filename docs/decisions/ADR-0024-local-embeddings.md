# ADR-0024: Tìm theo nghĩa bằng embedding chạy tại máy

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-001, REQ-005, REQ-006
- Cho phép cache vector trên đĩa, khác phần "chưa có index trên đĩa" của [ADR-0003](ADR-0003-keyword-search-first.md). Giữ BM25 và việc quét lại mỗi lần tìm.

## Bối cảnh

Từ điển Việt–Anh, `--rewrite` và cách cắt theo khai báo đạt 14 đến 15 trên 20 câu của bộ cổng M3 cũ, dưới ngưỡng 17/20. Cả ba vẫn so từ với từ, nên bỏ lỡ mã không chung từ nào với câu hỏi. Khi thử nhanh, chuỗi giao diện tiếng Việt có độ tương đồng cao nhất với câu hỏi tiếng Việt, nên không thể xếp hạng chỉ bằng embedding.

## Quyết định

Ngày 26/12/2026, người dùng chốt:

1. Dùng `llama-server` với cờ `--embedding`, chỉ trên loopback theo [ADR-0004](ADR-0004-llama-server-on-loopback.md). Không thêm crate.
2. Model là EmbeddingGemma 2 bản Q8_0 từ `ggml-org/embeddinggemma-2-GGUF`, giấy phép Apache-2.0, SHA-256 `2188ac1deca4b77dffefd603c2776a9d76d9d74ec01841392982ebb840b09135`. Người dùng tự tải, FLOW không tải model.
3. Cho phép ghi vector xuống đĩa cho riêng việc này: một tệp mỗi repo trong `~/.flow-local/embeddings`, thư mục 0700, tệp 0600, khoá theo hash nội dung đoạn, model và phiên bản cách cắt. Đường dẫn tương đối cũng vào hash, vì nó là một phần văn bản gửi cho model. Không lưu văn bản mã. Xoá thư mục này là xoá cache.
4. Chỉ bật khi có `search --semantic`. Tìm mặc định, MCP, `context` và `ask` không đổi.

Cách kết hợp với BM25 do số đo trên bộ phát triển quyết định, ghi ở [hướng 4 trong lộ trình](../product/roadmap.md#hướng-4-embedding-2026-12-26).

## Hệ quả

Lần tìm đầu trên một repo phải tính vector cho mọi đoạn. Các lần sau chỉ tính đoạn đổi nội dung hoặc nằm trong tệp đổi tên. Đổi model, đổi cách cắt hoặc di chuyển repo thì tính lại hết. Tệp của repo đã di chuyển hoặc đã xoá nằm lại tới khi người dùng xoá. Người dùng `--semantic` phải chạy thêm một máy chủ model.

Vector không phải văn bản mã nhưng vẫn mang thông tin về nội dung, nên được giữ riêng như dữ liệu nhạy cảm. Cổng M3 vẫn cần bộ câu độc lập.
