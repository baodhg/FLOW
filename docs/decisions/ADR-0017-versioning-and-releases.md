# ADR-0017: Đánh số phiên bản và phát hành

- Trạng thái: Đã chốt
- Ngày: 2026-12-26
- Yêu cầu: REQ-011, REQ-012, REQ-045
- Bổ sung [ADR-0006](ADR-0006-commits-and-merging.md)

## Bối cảnh

Lõi, CLI và Desk dựng từ cùng commit. Khai số ở nhiều nơi khiến gói ứng dụng, đầu ra CLI và thông tin gửi cho agent có thể lệch nhau. Mọi thay đổi trên `main` đều phải đi qua PR.

## Quyết định

- Dùng SemVer. Bốn crate kế thừa `workspace.package.version` trong `Cargo.toml` gốc. Tauri lấy số từ Cargo. Gói giao diện riêng tư bỏ trường phiên bản. Chuẩn đầu ra vẫn có số riêng theo ADR-0009.
- Bản ổn định mang tag `vX.Y.Z`. Bản thử mang tag `vX.Y.Z-rc.N`, đánh dấu prerelease trên GitHub và chỉ tải tay. Không có kênh beta. Dự kiến phát hành lần đầu ở `v0.2.0` bằng PR riêng. Giữ dòng `0.x` tới khi chốt cam kết tương thích cho cài đặt và đầu ra CLI.
- Người phát hành chọn số. Tiêu đề các commit đã squash từ bản trước chỉ gợi ý mức tăng theo bảng dưới. Khi có nhiều loại, lấy mức cao nhất.

| Tiêu đề | Dòng 0.x | Từ 1.0.0 |
|---|---|---|
| Có `!` báo phá tương thích | minor | major |
| `feat` | minor | minor |
| `fix`, `perf` | patch | patch |
| Chỉ có `docs`, `test`, `chore`, `ci`, `refactor` | Không cần phát hành | Không cần phát hành |

1. Mở PR `chore: release vX.Y.Z`, chỉ đổi số trong `Cargo.toml` gốc và cập nhật `Cargo.lock`. Bản thử thêm hậu tố tương ứng. PR tính năng giữ nguyên số.
2. Sau khi PR vào `main`, kiểm số lớn hơn bản trước và tag chưa tồn tại. Chỉ tạo tag `v*` từ commit phát hành trên `main`.
3. Tạo GitHub Release nháp cho commit đó. Lấy ghi chú từ tiêu đề PR kể từ bản ổn định trước, biên tập bằng tiếng Anh và kiểm các tệp trước khi công khai. Không duy trì thêm `CHANGELOG.md`.
4. Người phát hành công khai bản nháp và tag. Không dời hay xoá tag. Nếu bản đã ra có lỗi thì phát hành bản vá mang số cao hơn.

## Hệ quả

Ngày 2026-12-31, người dùng chốt các bản tiếp theo vẫn chỉ có mã nguồn, hỗ trợ Desk trên macOS Apple silicon và `flow-local` trên macOS, Ubuntu. Danh sách phải kiểm trước khi phát hành, kết quả diễn tập và điều còn mở ở [Phát hành](../product/release.md).

Chưa có tài khoản Apple Developer nên chưa làm quy trình tự động ký Developer ID và notarize. Khi có tài khoản, bổ sung bước ký, notarize và kiểm bằng `codesign` và `stapler` trước khi phát hành gói cài. Trước đó, người dùng có thể tự dựng từ mã nguồn. Việc cài ngay trong Desk vẫn là đề xuất ở REQ-044.
