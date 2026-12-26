# ADR-0021: Tìm mã tiếng Anh từ câu tiếng Việt theo hai lớp

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-005, REQ-006, REQ-018
- Đổi thứ tự thử trong [ADR-0003](ADR-0003-keyword-search-first.md).

## Bối cảnh

Trên 52 câu phát triển có bằng chứng chính, tìm theo từ khoá đạt 19/26 câu tiếng Anh và 8/26 câu tiếng Việt. Từ tiếng Việt dễ khớp chuỗi giao diện hơn tên định danh tiếng Anh. Các bản JavaScript dựng từ cùng nguồn TypeScript cũng chiếm nhiều vị trí trong năm đoạn đầu. Agent dùng `flow_search` cần tìm được mã khi máy không chạy model.

## Quyết định

Ngày 26/12/2026, người dùng chốt làm hai lớp và đo riêng từng lớp. Giữ BM25 trên đoạn 40 dòng và quét lại khi tìm.

1. Làm trước lớp không cần model trong lõi chung. Giữ từ gốc, thêm từ tiếng Anh theo từ điển lập trình biên dịch cùng binary với trọng số thấp hơn. Giảm điểm bản dịch và bản dựng có nguồn tương ứng. Các tệp này vẫn có thể xuất hiện trong kết quả.
2. Thử sau ở PR riêng việc để model viết lại truy vấn khi có `llama-server`. Đo phần thay đổi so với lớp 1 trên cùng bộ phát triển.

## Hệ quả

CLI và MCP dùng cùng cách tính điểm. Từ đa nghĩa có thể dẫn tới mã không liên quan, còn tên thư mục chỉ là dấu hiệu nhận biết bản dịch. Việc ghép bản dựng với nguồn dựa vào đường dẫn nên có thể bỏ sót bản đổi tên hoặc gộp nhiều tệp. Các kết quả trên [bộ phát triển](../product/roadmap.md) chỉ dùng để so sánh. Cổng M3 vẫn cần bộ câu độc lập.

### Thử nghiệm ngày 26/12/2026

Sau ADR-0023, người dùng duyệt thử thay trọng số đường dẫn, tên khai báo và giảm điểm đoạn trùng. [Đối chứng trên ba bộ phát triển](../product/roadmap.md#đối-chứng-xếp-hạng-sau-adr-0023-26122026) không tăng số câu tìm được bằng chứng. Giữ nguyên cách xếp hạng và giới hạn hiện hành.
