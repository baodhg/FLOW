# ADR-0003: Tìm bằng từ khoá trước, chưa có index trên đĩa

- Trạng thái: Đã chốt
- Ngày: 2026-12-23
- [ADR-0021](ADR-0021-vietnamese-search.md) đổi thứ tự thử ở M3, làm lớp không cần model trước.
- [ADR-0023](ADR-0023-declaration-chunks.md) thay đoạn 40 dòng cố định bằng đoạn theo khai báo.
- [ADR-0024](ADR-0024-local-embeddings.md) cho phép cache vector trên đĩa khi dùng `search --semantic`.
- Yêu cầu: REQ-005

## Bối cảnh

Trao đổi gốc đề xuất LanceDB, embedding và Tree-sitter. Đo trên một backend khoảng 1.300 tệp: quét và xếp hạng mất khoảng 1 giây. Trên 20 câu hỏi, nền đạt 14 và bản thử 0.1 đạt 13; phần lớn câu trượt là câu tiếng Việt trên mã tiếng Anh.

## Quyết định

BM25 trên đoạn 40 dòng, quét lại mỗi lần. Cải tiến đầu tiên được thử là để model viết lại truy vấn.

## Hệ quả

Không có dữ liệu cũ phải đồng bộ hay xoá. Xem lại khi tìm kiếm vượt 2 giây ở repo thật, hoặc khi viết lại truy vấn không đạt cổng M3.
