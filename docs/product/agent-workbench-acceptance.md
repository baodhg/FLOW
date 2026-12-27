# Nghiệm thu giao diện tạo phiên và giao việc

Bản này ghi nguồn thiết kế, ảnh và cách thử giao diện agent của bản `agent-workbench-2026-12-27-r2`, theo [quy trình nghiệm thu UI/UX](design.md#người-dùng-trực-tiếp-nghiệm-thu).

## Phiên bản và nguồn tham khảo

Bản r2 ghép giao diện `9c8e311` với xử lý tạo phiên của `d23f3e7`. Ngày 27/12/2026, bốn ảnh bảng tạo phiên ở các bước 1, 2 và 13 được chụp lại bằng Chrome headless trên macOS. Mười ba ảnh bảng giao việc giữ từ r1 trên Windows vì phần này không đổi. Cả hai lần dùng `ui/preview.mjs`. Toàn bộ agent, worktree, mã, diff, số đo tài nguyên, tạo phiên và gửi terminal trong ảnh là dữ liệu mẫu. Lỗi gửi và độ trễ được tiêm vào IPC giả. Không gọi agent thật.

| Mẫu | Hành vi tham khảo | Áp dụng và điều chỉnh |
|---|---|---|
| [Affect UI Agent Workbench](https://www.affectui.com/components/agent-workbench) | Xem nhiệm vụ và phần agent được nhận trong cùng một vùng làm việc | Nhiệm vụ và chip ngữ cảnh ở trái, toàn bộ bản gửi ở phải. Giữ bố cục Workspace và nguồn dữ liệu FLOW; không thêm sơ đồ công cụ hoặc tiến độ chưa đo. |
| [Affect UI Chat Composer](https://www.affectui.com/components/chat-composer) | Gắn lựa chọn người nhận, ngữ cảnh và trạng thái gửi với ô soạn | Giữ logo, nhà cung cấp, chọn một phiên; thêm Ctrl/Cmd+Enter. Enter thường vẫn xuống dòng để tránh gửi khi đang soạn mã hoặc nhập tiếng Việt. |

Tự dựng bằng kit, font và màu FLOW; không sao chép mã Pro, không thêm thư viện hoặc tài nguyên ngoài khi chạy. Chuyển động mở bảng dùng token hiện có và tắt khi người dùng bật giảm chuyển động. HandoffRelay và các kiểm tra danh tính phiên, quyền, nội dung, giới hạn vẫn dùng luồng cũ.

## Ảnh theo bước

| Bước | Thao tác và kết quả | Ảnh |
|---|---|---|
| 1 | Bấm dấu cộng ở worktree: thấy tên bảng, các agent, nơi chạy, nhánh và kế hoạch; có nút đóng | [1340 × 836 tối](../../.github/review/agent-workbench-01-launcher-1340-dark.png), [1024 × 768 sáng](../../.github/review/agent-workbench-01-launcher-1024-light.png) |
| 2 | Thu xuống 400 × 300: bảng nằm trọn trong cửa sổ, cuộn tới nút chính được; Escape hủy khi chưa gửi yêu cầu | [Cửa sổ thấp, sáng](../../.github/review/agent-workbench-02-launcher-400-light.png) |
| 3 | Mở Giao việc: focus ở nhiệm vụ, chưa chọn khi có nhiều phiên; bản xem trước và ngữ cảnh rỗng rõ ràng | [1340 × 836 tối](../../.github/review/agent-workbench-03-request-empty-1340-dark.png) |
| 4 | Chọn một agent, nhập nhiệm vụ; bản xem trước khớp văn bản gửi và có bộ đếm | [1340 tối](../../.github/review/agent-workbench-04-request-ready-1340-dark.png), [1340 sáng](../../.github/review/agent-workbench-04-request-ready-1340-light.png), [1024 tối](../../.github/review/agent-workbench-04-request-ready-1024-dark.png), [1024 sáng](../../.github/review/agent-workbench-04-request-ready-1024-light.png) |
| 5 | Giả lập lỗi ghi terminal: giữ nhiệm vụ, hiện nguyên nhân, không tự thử lại | [1024 × 768 tối](../../.github/review/agent-workbench-05-request-error-1024-dark.png) |
| 6 | Chủ động gửi lại và giữ phản hồi: hiện Đang gửi, nút gửi bị khóa và có aria-busy | [1024 × 768 tối](../../.github/review/agent-workbench-06-request-sending-1024-dark.png) |
| 7 | Cho phản hồi giả hoàn tất: hiện Đã gửi; tổ hợp gửi tiếp không tạo lần ghi mới | [1024 × 768 tối](../../.github/review/agent-workbench-07-request-sent-1024-dark.png) |
| 8 | Nhập 65.537 ký tự: số đếm báo vượt và không gửi được; đóng bảng không gửi | [1024 × 768 tối](../../.github/review/agent-workbench-08-request-blocked-1024-dark.png) |
| 9 | Từ diff mở tệp và kèm tệp vào yêu cầu: chip ghi nguồn/phạm vi, bản gửi có nguồn. Bỏ chip thì chỉ còn nhiệm vụ | [1024 × 768 tối](../../.github/review/agent-workbench-09-request-context-1024-dark.png) |
| 10 | Từ Bàn giao mở Giao việc: giữ phiên nguồn, người nhận và phần Không gửi. Chọn nơi nhận rồi gửi; luồng cũ hoàn tất và hiện biên nhận | [1024 × 768 tối](../../.github/review/agent-workbench-10-handoff-1024-dark.png) |
| 11 | Thu xuống 620 × 760: hai vùng thành một cột, đọc bằng cuộn, footer vẫn truy cập được | [620 × 760 tối](../../.github/review/agent-workbench-11-request-620-dark.png) |
| 12 | Mở Giao việc ở cây không có agent nhận: chỉ có trạng thái rỗng và chép yêu cầu, không có nút gửi | [1024 × 768 tối](../../.github/review/agent-workbench-12-request-no-agent-1024-dark.png) |
| 13 | Mở bảng tạo phiên, chọn codex: thấy kế hoạch và tùy chọn stdio hiện có. Bấm Tạo và chạy tạo đúng một phiên giả | [1024 × 768 tối](../../.github/review/agent-workbench-13-launcher-codex-1024-dark.png) |

## Thử trực tiếp cùng bản

Trong thư mục `ui`, chạy `npm ci` rồi `node preview.mjs --port 5184`; mở `http://127.0.0.1:5184`. Trên Windows, dừng preview trước khi chạy lại `npm ci` để tránh tệp esbuild đang được giữ. Bản preview chỉ dùng dữ liệu mẫu, không chạy chương trình agent.

1. Xóa khóa `flow-preview-interface` trong Local Storage của địa chỉ preview rồi tải lại để đặt lại bố cục mẫu. Tải lại trang đặt lại nhiệm vụ, ngữ cảnh và các phiên giả trong bộ nhớ.
2. Chọn Worktree, phiên codex trong `feat/activity-panel`. Làm theo bước 1–4 bằng chuột, rồi bằng Tab, Shift+Tab, Enter và Space. Nút Đóng và Escape phải trả lại chỗ đang thao tác. Mở bảng tạo phiên không được tự tạo phiên.
3. Trong Giao việc, kiểm logo và nhà cung cấp của người nhận, toàn bộ bản xem trước và chip nguồn. Thử Enter thường và Shift+Enter để xuống dòng; Ctrl+Enter trên Windows hoặc Cmd+Enter trên Mac chỉ gửi một lần khi đã có người nhận và nhiệm vụ hợp lệ. Khi đang nhập tiếng Việt bằng IME hoặc giữ phím không được gửi lặp.
4. Thử bước 8–13. Bước 5–6 trong ảnh dùng lỗi và độ trễ được tiêm vào IPC giả; preview thông thường trả thành công nên không tự tạo được hai trạng thái này. Không dùng gửi lại nhiệm vụ tới agent thật để tái hiện lỗi mô phỏng.
5. Lặp ở 1340 × 836 và 1024 × 768, sáng/tối; thu xuống 620 × 760 và 400 × 300. Kiểm các phần dài cuộn được, không mất nút chính. Bật giảm chuyển động trong hệ điều hành hoặc DevTools, mở lại hai bảng và kiểm tra không có hiệu ứng mở.
6. Sau nghiệm thu preview, chạy bộ lệnh của repo và thử trên Desk/macOS với một nhiệm vụ vô hại, agent do người thử chọn. Kiểm PTY, WebKit, bộ gõ tiếng Việt, VoiceOver và tên nhà cung cấp trước khi gửi.

7. Khi phản hồi tạo phiên đang chờ, nhấn Escape và bấm ngoài bảng. Bảng phải giữ nguyên. Khi có lỗi cho phép thử lại, giữ Enter trên nút Huỷ. Không được phát sinh yêu cầu tạo phiên thứ hai.

## Bằng chứng và giới hạn

| Kiểm tra ngày 2026-12-27 | Kết quả |
|---|---|
| `npm ci` | Đạt; không thêm phụ thuộc |
| Typecheck, test, build UI | Bản r1 qua 274 test trên Windows. Bản r2 qua 277 test trên macOS. |
| Test shortcut trước khi triển khai | Đỏ vì thiếu export; sau sửa đạt cho Ctrl/Cmd Enter và các trường hợp IME, 229, repeat, Alt, Shift, Enter thường |
| Bảng tạo phiên trước/sau khi sửa tại 400 × 300 | Trước: cao 455 px, đáy 463 px, vượt cửa sổ. Sau: cao 284 px, đáy 292 px; cuộn tới nút tạo được |
| Chrome với IPC giả trên macOS, bản r2 | Khi IPC chậm, Escape và bấm ngoài giữ bảng mở. Giữ Enter trên Huỷ vẫn chỉ có một yêu cầu tạo phiên. |
| Chrome với IPC giả, bản r1 | Đạt các bước ở trên, khôi phục focus bảng tạo phiên, không tạo khi hủy, bàn giao có biên nhận, tạo đúng một phiên giả; không ghi nhận lỗi JavaScript |
| Giảm chuyển động | Hai bảng có animation-name: none khi bật prefers-reduced-motion |
| Review độc lập mã T1–T2 | Không phát hiện mục chặn trong diff tới `9c8e311` |
| Rust trên Windows, bản r1 | Chưa chạy được fmt, Clippy và test vì máy thiếu Cargo. |
| Desk/macOS, agent thật, PTY/WebKit, VoiceOver và bộ gõ IME thật | Chưa kiểm; sự kiện bàn phím tự động không thay cho bộ gõ thật |

## Xác nhận của người dùng

| Phần | Trạng thái |
|---|---|
| Xem ảnh r2: bảng tạo phiên và bảng giao việc, sáng/tối, các kích thước trên | Chờ người dùng xác nhận |
| Tự thao tác cùng bản r2: chuột, bàn phím, ngữ cảnh, bàn giao, gửi và hủy | Chờ người dùng xác nhận riêng |

Khi duyệt, ghi người duyệt, ngày, phiên bản, màn hình và phạm vi được chấp nhận vào từng dòng. Mọi phần UI thay đổi còn chờ cả hai bước này trước khi đưa vào sản phẩm; không suy ra nghiệm thu từ yêu cầu triển khai hoặc kết quả kiểm tra tự động.
