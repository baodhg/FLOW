# Đóng góp

## Giấy phép đóng góp

Khi gửi pull request, bạn đồng ý rằng phần đóng góp được phát hành theo giấy phép MIT của dự án, và bạn có quyền đóng góp nội dung đó.

## Ranh giới với dự án khác

Bộ skill chỉ chứa nguyên lý đã khái quát. Không đưa vào:

- mã, tài liệu hay câu chữ chép từ dự án khác, nhất là dự án của công ty hoặc khách hàng;
- tên riêng, số liệu, sự cố, từ vựng nghiệp vụ, dữ liệu thật.

Ví dụ minh hoạ dùng miền hư cấu "thư viện cho mượn sách". Trước khi gửi, đối chiếu với các dự án bạn đang làm:

```
flow provenance --against <thư mục dự án>
```

## Chạy kiểm tra

```
npm test
node bin/flow.mjs selftest
node bin/flow.mjs secrets scan --path .
```

Sửa lỗi thì thêm test thất bại trước khi sửa. Không nới công cụ kiểm tra để cho qua.

## Quy ước

- Mã: định danh tiếng Anh, không chú thích, không thêm phụ thuộc ngoài.
- Commit: Conventional Commits, tiêu đề tiếng Anh.
- Tài liệu skill: tiếng Việt có dấu.
- Tiêu đề commit tạo nên `CHANGELOG.md`, nên viết để người dùng đọc hiểu. Không sửa tay số phiên bản hay các mục do release-please sinh.

## Phiên bản

- Nguồn sự thật là tag `vX.Y.Z` trên `main` do release-please tạo. `package.json`, `.release-please-manifest.json` và `CHANGELOG.md` không sửa tay.
- `feat` tăng minor, `fix` tăng patch, `!` hoặc `BREAKING CHANGE` là thay đổi phá vỡ.
- Thay đổi tới thứ người dùng cài (mục trong `files` của `package.json`, trừ tài liệu) phải dùng `feat`, `fix`, `perf`, `revert`, `deps`, hoặc có `!`. Dùng `docs`, `chore`, `test`, `ci` thì release-please bỏ qua và thay đổi không bao giờ tới người dùng. CI chặn bằng `.github/scripts/check-release-types.mjs`, soát từng commit và tiêu đề PR.
- Không sửa tay skill đã cài trên máy. Sửa ở đây, phát hành, rồi cài lại; skill đã cài là link vào gói nên luôn cùng phiên bản với `flow --version`.
- Nhánh đã merge thì xoá, kể cả worktree của nó.

## Phát hành

release-please đọc các commit trên `main` và mở một PR phát hành gồm số phiên bản và `CHANGELOG.md`. Merge PR đó thì CI tạo tag, bản phát hành trên GitHub và đăng lên npm kèm provenance qua trusted publishing. Không cần token npm và không đăng tay.

PR do release-please mở không tự chạy CI vì GitHub không kích hoạt workflow từ token mặc định. Nếu cần kiểm tra, đóng rồi mở lại PR đó. Bước đăng gói luôn chạy lại toàn bộ test trước khi đăng.
