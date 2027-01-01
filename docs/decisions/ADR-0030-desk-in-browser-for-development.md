# ADR-0030: Chạy Desk trong trình duyệt khi phát triển

- Trạng thái: Đã chốt
- Ngày: 2026-12-30
- Yêu cầu: REQ-023, REQ-053

## Bối cảnh

Muốn xem một thay đổi giao diện trên dữ liệu thật, người dùng phải dựng app, thoát app cũ rồi mở app mới. `npm run preview` cập nhật ngay nhưng chỉ có dữ liệu mẫu. Ngày 2026-12-30 người dùng yêu cầu một bản chạy web có hành vi như app, để giao diện cập nhật ngay khi sửa và chỉ dựng app khi cần.

[ADR-0014](ADR-0014-tauri-desk-workspace.md) chốt chức năng chạy lệnh chỉ có trong Desk và Desk không mở cổng mạng. Bản web dùng được terminal và agent thì phải mở một cổng trên máy, nên trái điểm đó.

## Quyết định

1. `npm run web` chạy chính lõi Desk và chính giao diện của Desk. Crate `web/` chỉ thay cửa sổ WebKit bằng trình duyệt: lệnh từ trang đi vào đúng bộ xử lý và đúng danh sách quyền của cửa sổ `main`. Không có lệnh giả và không có bản giao diện thứ hai.
2. Đây là ngoại lệ của ADR-0014, chỉ cho người phát triển FLOW chạy từ mã nguồn. `flow-desk` không phụ thuộc `flow-web`, nên app phát hành không có mã mở cổng.
3. Cổng chỉ nghe ở `127.0.0.1` và đạt [điều kiện cho giao diện trong trình duyệt](../architecture/security.md#điều-kiện-cho-giao-diện-trong-trình-duyệt), trừ hai điều kiện dành cho bản chỉ đọc: bản web có mọi quyền của Desk, và tệp giao diện đọc từ `target/web-ui` thay vì từ binary.
4. Mỗi lần chỉ một trang dùng được, như một cửa sổ chính. Trang mở sau thay trang trước.
5. Hộp xác nhận và hộp chọn thư mục vẫn là hộp thoại của macOS. Trang không tự trả lời được.
6. Sửa CSS thì thay kiểu tại chỗ. Sửa TypeScript thì tải lại trang. Sửa Rust thì dựng lại lõi rồi chạy lại; terminal và agent sống qua lần đó nhờ [tiến trình giữ phiên](ADR-0028-session-host.md).
7. Bản web dùng cùng thư mục dữ liệu với app và là một Desk nữa theo [ADR-0029](ADR-0029-several-desks.md).
8. Trang đọc không kịp thì bị ngắt, không bị bỏ bớt tin. Bỏ một tin giữa chừng làm trang đợi mãi vì tin được xếp theo thứ tự. Trang bị ngắt tự tải lại, terminal nối lại đúng phiên và hiện phần đầu ra còn giữ. Các trần ở [Kiến trúc](../architecture/overview.md#bản-web-khi-phát-triển).

Đã cân nhắc:

- `tauri dev` với `devUrl`: giữ WebKit và tải lại nhanh, nhưng vẫn là cửa sổ app, không phải trình duyệt như người dùng yêu cầu, và phải thêm địa chỉ ngoài vào cấu hình của app phát hành.
- Dùng runtime giả của Tauri để trả lời trình duyệt: không có luồng chính, hộp thoại, menu và bộ đo thật, nên hành vi lệch app.
- Mở cổng ngay trong app phát hành: đưa bề mặt tấn công tới mọi người dùng.

## Hệ quả

- Xem thay đổi giao diện không cần dựng app. Số đo ở [Số đo](../architecture/measurements.md#cập-nhật-giao-diện-khi-phát-triển-2026-12-30).
- Vẫn phải thử app đóng gói trước khi phát hành hoặc khi sửa phần dưới đây, vì bản web không giống app ở các điểm này:
  - Bộ máy hiển thị là của trình duyệt. Safari cùng bộ máy với app, Chrome thì không.
  - Trình duyệt giữ vài phím tắt cho mình. Đã thử ⌘N: Chrome mở cửa sổ mới, kể cả ở chế độ cửa sổ ứng dụng. ⌘T và ⌘W nên được coi như vậy; dùng nút trên giao diện thay thế.
  - Tiến trình giữ phiên chạy từ binary, không phải từ app FLOW Agents, nên quyền riêng tư của macOS tính cho nơi mở lệnh.
  - Bản web không đặt mục nào lên thanh menu, vì nó thường chạy cùng lúc với app và sẽ hiện trùng CPU, RAM, mạng. Dải đo trong trang vẫn chạy. Người dùng chốt ngày 2027-01-01; trước đó bản web cũng vẽ các mục này.
- Trang mất luồng tự quay lại bằng tên cũ của nó. Lõi kiểm và cấp chỗ trong cùng một thao tác: chỗ trống thì nhận, trang khác đang giữ thì từ chối. Trang bị từ chối hiện nút để dùng lại FLOW; chỉ người dùng bấm nút, mở hoặc tải lại trang mới giành được chỗ. Sửa ngày 2026-12-31: trước đó trang này tự giành chỗ của trang mở sau.
- Lõi không phân biệt được người dùng tải lại trang với trình duyệt tự tải lại một thẻ nó đã bỏ khỏi bộ nhớ, nên trường hợp sau vẫn giành chỗ.
- Tải lại trang làm mất chữ đang gõ dở, như khi app tải lại trang.
- Chương trình chạy bằng tài khoản của người dùng và đọc được bộ nhớ của trình duyệt hoặc của lõi thì lấy được mã phiên. Bản web không chống được trường hợp này.
