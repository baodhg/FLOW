# ADR-0023: Cắt đoạn theo khai báo và cộng điểm tên định danh

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-005, REQ-006
- Đổi cách cắt đoạn trong [ADR-0003](ADR-0003-keyword-search-first.md). Giữ BM25 và việc quét lại mỗi lần tìm.

## Bối cảnh

Lượt chấm cổng M3 đầu tiên đạt 14/20 với hai lớp của [ADR-0021](ADR-0021-vietnamese-search.md) và 11/20 khi tìm mặc định, dưới ngưỡng 17/20. Đoạn 40 dòng cố định có thể cắt đôi một hàm hoặc gộp nhiều hàm không liên quan, và không biết đoạn đó khai báo gì.

## Quyết định

Ngày 26/12/2026, người dùng chốt thử cắt đoạn theo khai báo và cộng điểm tên định danh, không cần model. Nếu vẫn chưa đủ mới tính tới embedding.

1. Nhận diện khai báo của Rust, TypeScript, JavaScript, Python và Go bằng biểu thức chính quy và mức thụt dòng. Không thêm thư viện phân tích cú pháp.
2. Mỗi hàm, phương thức, kiểu là một đoạn, kèm chú thích và thuộc tính đứng ngay trước. Khối dài hơn 40 dòng chia thành các cửa sổ tối đa 40 dòng theo quy tắc bên dưới.
3. Tệp hoặc vùng không nhận diện được cũng dùng cùng quy tắc chia cửa sổ.
4. Từ truy vấn khớp tên khai báo được cộng tần suất trước khi tính BM25. Trọng số theo nguồn của từ giữ nguyên, nên từ gốc vẫn nặng hơn từ mở rộng.

Ngày 28/12/2026, người dùng chốt cách căn đầu cửa sổ ở mục 2 và 3. Cửa sổ đầu bắt đầu tại đầu vùng. Các mốc tiếp theo cách nhau 32 dòng tính từ đầu vùng, không cộng dồn độ lùi. Khi cửa sổ theo mốc đã chạm cuối vùng thì dừng, không thêm cửa sổ.

Từ mốc thứ hai, nếu có dòng trống ngay trước mốc thì giữ mốc. Nếu không, lùi tối đa 4 dòng để bắt đầu ngay sau dòng trống gần nhất trong vùng. Dòng chỉ chứa khoảng trắng cũng là dòng trống. Giữ mốc nếu không tìm được hoặc nếu lùi sẽ làm mất dòng cuối vùng. Lấy tối đa 40 dòng từ đầu đã căn và không vượt cuối vùng.

## Hệ quả

CLI, MCP, `context` và `ask` dùng cùng cách cắt. Đoạn thường ngắn hơn nên đường dẫn và dòng sát hơn, nhưng mỗi đoạn cũng mang ít ngữ cảnh hơn. Mã không thụt dòng theo quy ước quay về cửa sổ hoặc bị ngắt sớm. Số đo nằm ở [hướng 3 trong lộ trình](../product/roadmap.md#hướng-3-cắt-đoạn-theo-khai-báo-2026-12-26). Cổng M3 vẫn cần bộ câu độc lập.
