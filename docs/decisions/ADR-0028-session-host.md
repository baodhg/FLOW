# ADR-0028: Agent và terminal chạy trong tiến trình giữ phiên, sống qua lần thoát Desk

- Trạng thái: Đã chốt
- Ngày: 2026-12-29
- Yêu cầu: REQ-009, REQ-031, REQ-032, REQ-034, REQ-048

## Bối cảnh

[ADR-0014](ADR-0014-tauri-desk-workspace.md) đặt mọi tiến trình con sống cùng cửa sổ chính, nên thoát, cập nhật hoặc lỗi Desk đều làm mất việc agent đang làm. Người dùng muốn phiên đang chạy tự nối lại khi mở máy hôm sau, như trong terminal và ứng dụng của Claude, Codex. Orca làm được nhờ một tiến trình nền riêng giữ terminal.

Ngày 2026-12-29 đã thử bằng một app nhỏ, ký ad-hoc như FLOW hiện nay, trên macOS 27.3:

| Phép thử | Kết quả |
|---|---|
| Desk sinh tiến trình con, tiến trình con gọi `setsid` | Sống sau khi app thoát. Lúc app còn chạy, macOS tính quyền cho app; app thoát thì tính cho chính tiến trình con |
| Tiến trình chạy từ app riêng qua `open` hoặc `launchd` | Từ đầu đến cuối macOS tính quyền cho chính nó |
| Đọc `~/Desktop` lần đầu | macOS hỏi một lần, tiến trình con của nó dùng chung quyền |
| Thay app chính, chạy lại, chuyển thư mục, đổi giữa `open` và `launchd` | Không hỏi lại khi binary giữ nguyên |
| Chạy binary khác với cùng mã app | Hỏi lại. Sau đó bản cũ cũng bị hỏi lại, vì macOS chỉ nhớ một bản cho mỗi mã app |
| Agent trên mây trong sandbox hiện tại nối tới Unix socket ngoài vùng ghi | Nối được |
| Thêm `(deny network-outbound (subpath …))` cho thư mục socket | Bị chặn, kể cả qua symlink và đường dẫn tương đối. TCP loopback vẫn chạy |

Chưa thử: bản ký bằng Developer ID, đăng xuất khi tiến trình nền đang chạy, máy ngủ qua đêm.

## Quyết định

Người dùng chọn hướng này và duyệt hai điểm đầu ngày 2026-12-29. Cùng ngày người dùng chốt giữ trạng thái hook trong tệp ở điểm 4.

1. Đóng cửa sổ, thoát, cập nhật hoặc lỗi Desk thì agent và terminal chạy tiếp, không hỏi. Menu có thêm "Dừng mọi agent và thoát". Desk vẫn hỏi trước khi thoát nếu còn phiên chờ đến lượt hoặc chờ lệnh setup, vì phiên đó chưa có tiến trình agent.
2. Quy tắc "Không có daemon" của ADR-0014 và "Không có máy chủ nền" của REQ-009 có một ngoại lệ: tiến trình giữ phiên của Desk. CLI vẫn không để lại tiến trình nào.
3. Tiến trình giữ phiên là cùng binary với Desk, chạy từ một bản sao app riêng tên FLOW Agents. Desk khởi chạy nó bằng một việc `launchd` tạm thời, không cài mục khởi động cùng máy. Khi FLOW chưa được ký, mỗi bản có mã app riêng để hai bản không giành quyền của nhau.
4. Nó giữ PTY, trình canh, nơi ghi dòng sửa của từng agent và hồ sơ phiên. Tất cả chỉ ở trong RAM. Trạng thái hook vẫn nằm trong tệp `agent-hooks.jsonl` quyền `0600` cạnh `settings.json`, để Desk mở lại đọc được tín hiệu agent gửi lúc vắng mặt. Desk làm rỗng tệp khi mở mà không còn agent nào chạy. Desk giữ phần còn lại.
5. Desk nói chuyện với nó qua Unix socket trong thư mục quyền 0700, không mở cổng mạng. Cả hai đầu kiểm tra người dùng của bên kia. Sandbox của mọi agent chặn thư mục này; không chặn được thì không mở agent.
6. Mỗi tiến trình giữ phiên có tên socket riêng, không dùng lại. Desk nhận mọi tiến trình chưa có Desk nào giữ. Mỗi tiến trình nhận tối đa 40 terminal đang mở, quá số đó thì Desk mở thêm một tiến trình, vì macOS cho mỗi tiến trình 256 descriptor và một terminal dùng khoảng bốn. Terminal luôn vào đúng tiến trình đang ghi dòng sửa của phiên đó. Hai Desk mở cùng lúc dùng hai tiến trình và không thấy phiên của nhau.
7. Giao thức có số phiên bản và chỉ thêm trường. Liệt kê, nối, gõ, đổi cỡ và dừng giữ nguyên nghĩa, để Desk mới luôn điều khiển được phiên do bản cũ mở. Mỗi lần nhận quyền giữ có một số riêng; yêu cầu mang số cũ bị từ chối, kể cả trên kết nối mở sau khi Desk khác tiếp quản. Desk cũ không gửi số thì tính theo lúc kết nối.
8. Hết terminal và không còn Desk nối vào thì nó tự thoát. Nó lỗi thì trình canh dừng mọi phiên còn sót, như trước. Desk hết descriptor thì yêu cầu chờ tới khi có kết nối rảnh, không coi là tiến trình giữ phiên đã mất.

Đã cân nhắc:

- Chỉ mở lại phiên bằng `--resume`: đơn giản và dùng được cả sau khi khởi động lại máy, nhưng việc đang làm dở bị ngắt và terminal thường bị mất. Có thể thêm sau.
- Sinh tiến trình con bằng `setsid`: không cần bản sao app, nhưng quyền đọc thư mục đổi giữa chừng khi Desk thoát.
- Một tên socket chung: phải xử lý tranh chấp khi hai bên cùng thay tên đó. Tài liệu của Orca ghi nhiều lỗi thuộc loại này.

### Tương thích giữa các bản

Người dùng chốt ngày 2026-12-31: phiên do bản cũ giữ vẫn được nối lại và điều khiển, và FLOW nói rõ khả năng nào thiếu.

Số phiên bản giao thức chỉ cho biết hai bên đọc được tin của nhau. Khả năng là chuyện khác, và được nhận ra từ chính câu trả lời khi nhận quyền giữ: có trường của khả năng đó thì có, thiếu thì coi là không có. Không suy khả năng từ số phiên bản, ngày dựng hay tên bản.

"Chặn yêu cầu trễ" nghĩa là: Desk đã bị thay thì không gõ, dừng hay đóng được phiên nữa, kể cả bằng kết nối mở sau khi bị thay. Muốn có, cả hai bên phải biết số lượt giữ: tiến trình giữ phiên cấp số, Desk gửi kèm số.

| Tiến trình giữ phiên | Desk vừa bị thay | Nối lại, điều khiển | Yêu cầu trễ |
|---|---|---|---|
| Có cấp số (từ `e213a713`) | Có gửi số | Có | Bị chặn trên mọi kết nối |
| Có cấp số | Không gửi số (`d5910c4f`, `e97cba50`) | Có | Chỉ chặn kết nối mở trước khi bị thay |
| Không cấp số (`d5910c4f`, `e97cba50`) | Bản nào cũng vậy | Có | Chỉ chặn kết nối mở trước khi bị thay |
| Khác số phiên bản giao thức | Bản nào cũng vậy | Không | Desk không gửi gì; phiên chạy tiếp và Desk báo hai số phiên bản |

Bản 0.2.0 không có tiến trình giữ phiên. Hai bản không cấp số chỉ là bản dựng ngày 2026-12-29 và 2026-12-30, chưa phát hành.

- Phiên do tiến trình không cấp số giữ có `refuses_replaced_desk` là sai, và chi tiết phiên agent nói rõ giới hạn này. Terminal thường không có dòng này.
- Trường hợp Desk cũ không gửi số thì Desk mới không nhận ra được, vì tiến trình giữ phiên không biết trước kết nối nào là của ai. Đây là giới hạn đã biết của hai bản trên.
- Không tự chuyển, dừng hay mở lại phiên để nâng khả năng, vì việc đó làm mất việc agent đang làm. Phiên mới luôn mở trong tiến trình có cấp số, kể cả khi tiến trình cũ còn chỗ. Tiến trình cũ tự thoát khi hết phiên và không còn Desk nối vào.
- Khả năng mới sau này thêm một trường tùy chọn vào câu trả lời, một dòng vào bảng này và một test với bản thiếu trường. Đổi nghĩa tin cũ thì tăng số phiên bản.

## Hệ quả

- Agent có thể dùng hạn mức khi không còn cửa sổ Desk nào.
- Đăng xuất, khởi động lại hoặc tắt máy vẫn dừng mọi phiên, nên Desk vẫn hỏi như [ADR-0015](ADR-0015-unsafe-only-in-quit-crate.md) nếu đang mở.
- macOS hỏi quyền đọc thư mục cho FLOW Agents riêng với FLOW. Khi chưa ký, mỗi bản mới hỏi lại.
- Bản sao app tốn thêm dung lượng bằng một binary, khoảng 15 MiB, trên ổ không sao chép kiểu APFS.
- Tệp trạng thái hook tự làm rỗng khi vượt 1 MiB. Nếu việc đó xảy ra lúc Desk vắng mặt, tín hiệu cũ hơn mất và agent chưa gửi tín hiệu mới sẽ hiện trạng thái ước đoán.
