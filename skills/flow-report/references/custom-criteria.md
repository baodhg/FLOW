# Tiêu chí tuỳ chỉnh

Chọn "Tuỳ chỉnh" thì hỏi tiếp tối đa 3 câu chọn nhiều. Tiêu chí cần dữ liệu chỉ hiện khi có dữ liệu.

| Câu | Tiêu chí | Điều kiện hiện |
|---|---|---|
| Công việc | Ngày mai, Việc phát sinh | Luôn hiện |
| | Tiến độ | `plans[].total` lớn hơn 0 |
| | Bằng chứng | Có commit hoặc PR |
| Vướng mắc | Blocker, Rủi ro | Luôn hiện |
| | Quyết định đã chốt | Plan có ghi chú `decision` |
| Khác | Việc ngoài code, Giờ làm, Trạng thái chung | Luôn hiện |
| | Review, hỗ trợ | `pullRequests.reviewed` có mục, hoặc không đọc được PR |
