# Xếp nhóm và viết báo cáo

## Xếp nhóm

| Nhóm | Điều kiện |
|---|---|
| Done | Mọi phần của việc đã merge qua PR thì tự xếp vào đây. Việc đẩy thẳng lên nhánh chính hoặc có phần chưa merge phải được người dùng xác nhận |
| On-going | Chưa xong: PR đang mở, thay đổi chưa commit, plan đang chạy, hoặc việc không được chọn là xong |
| Pending | Việc đang kẹt hoặc chưa bắt đầu, ghi nhãn lý do |

- Nhóm trống thì ghi "Không có", không bỏ nhóm.
- Việc chưa bắt đầu đã nằm ở mục Ngày mai thì không lặp ở Pending.
- Việc On-going có `checks: failing` hoặc `reviewDecision: CHANGES_REQUESTED` thì nêu ra, vì đó là lý do chưa xong.
- Blocker ghi đủ: cần gì, từ ai, chờ từ ngày nào, cần trước khi nào, trễ thì ảnh hưởng gì. Thiếu thì hỏi, không tự nghĩ ra.
- Việc phát sinh là việc không có trong plan và không có trong lời hẹn của `previous`. Không có hai nguồn đó thì hỏi người dùng, không tự gắn nhãn.
- Trạng thái chung (Đúng tiến độ, Có rủi ro, Trễ) do người dùng chọn. Có thể gợi ý kèm căn cứ.

## Viết

Dùng khuôn của mục đích đã chọn trong `templates.md`.

- Tên người báo cáo: tên người dùng đã nói, không có thì `identities.names[0]`.
- Ngày tiêu đề là ngày cuối nằm trong khoảng; `window.end` là mốc không tính vào. Báo cáo khoảng đã qua thì đổi mục "Ngày mai" thành "Tiếp theo".
- Có `tickets` thì đặt mã ở đầu dòng của bản gửi nhóm, bỏ khi báo cáo miệng.
- Nguồn của từng dòng đưa trong ghi chú kèm bản nháp, không nằm trong báo cáo trừ khi chọn Bằng chứng.
- Có tag mà người dùng nói chưa deploy thì ghi rõ "chưa deploy", để tag không bị hiểu là đã phát hành.
- Báo cáo nhiều repo thì ghi tên repo đầu dòng.
- Báo cáo gửi nhóm hoặc cấp trên dùng `language.team`. Tự xem lại dùng `language.user`. Không có thì theo ngôn ngữ người dùng đang viết. Người dùng nói khác thì theo người dùng.
- Cho người dùng xem bản nháp và sửa đến khi họ ưng.
- Có `previous` thì so với điều đã hẹn; việc đã hẹn mà chưa làm thì nêu trong lúc nháp để người dùng quyết có đưa vào không.
