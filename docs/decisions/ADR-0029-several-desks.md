# ADR-0029: Cho mở nhiều Desk cùng lúc

- Trạng thái: Đã chốt
- Ngày: 2026-12-29
- Yêu cầu: REQ-032, REQ-048

## Bối cảnh

Một người có thể mở hai Desk trên cùng một máy: bản đã cài cạnh bản vừa build, hoặc `open -n`. [ADR-0028](ADR-0028-session-host.md) đã chốt hai Desk dùng hai tiến trình giữ phiên và không thấy phiên của nhau, nhưng chưa có quyết định nào nói việc mở hai Desk là được hỗ trợ hay chỉ là chưa bị chặn.

Hai Desk dùng chung tệp cạnh `settings.json` và chung các worktree. Nơi giữ từng trạng thái ở [Trạng thái](../architecture/state.md).

## Quyết định

Người dùng duyệt ngày 2026-12-29.

1. Desk không chặn bản mở sau và không chuyển sang cửa sổ của bản trước.
2. Tệp dùng chung phải ghi được từ hai Desk mà không mất phần của nhau. `settings.json` và `inbox.json` đi qua `SettingsFile::change`, có khoá theo thư mục. Thêm tệp dùng chung mới thì theo cách này và có test hai Desk cùng ghi.
3. `agent-hooks.jsonl` chỉ bị làm rỗng khi mở Desk mà không còn terminal hoặc agent của Desk nào, hoặc khi tệp vượt 1 MiB. Trường hợp sau mất tín hiệu cũ của cả hai Desk, như khi chỉ có một Desk.
4. Lượt ghi Git (`GitTurns`) chỉ xếp hàng trong một Desk. Giữa hai Desk, cũng như giữa Desk và agent, việc ghi dựa vào bản người dùng đã xem và khoá index của Git: nội dung được chọn đã đổi thì lõi từ chối, không ghi đè.
5. Mỗi Desk chỉ hiện phiên của mình. Cây có agent do Desk kia mở thì Desk này không cảnh báo trước khi đổi nhánh, merge hoặc rebase.

Đã cân nhắc:

- Chỉ cho một Desk: tránh được điểm 5, nhưng không chạy được bản build cạnh bản đang dùng, và agent bên ngoài Desk vẫn ghi vào cùng cây nên các phép bảo vệ ở điểm 4 vẫn phải có.
- Cho hai Desk thấy phiên của nhau: phải đổi điểm 6 của ADR-0028 và giao thức của tiến trình giữ phiên. Để lại tới khi có người cần.

## Hệ quả

- Mở thêm một Desk không làm mất cài đặt, hộp tin hay tín hiệu hook của Desk đang chạy. Đã có test cho cài đặt và hộp tin.
- Điểm 5 là giới hạn đã biết: người dùng phải tự biết agent đang chạy ở Desk kia.
- Muốn chuyển sang một Desk thì viết ADR mới thay bản này.
