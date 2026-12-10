# Hỏi người dùng

Mọi quyết định của người dùng được đưa thẳng lên chat kèm lựa chọn. Tài liệu chỉ là biên bản, vì không ai đọc câu hỏi nằm trong tệp.

- Chỉ hỏi điều thật sự thuộc quyền họ. Phần còn lại tự quyết và liệt kê mỗi việc một dòng.
- Hỏi sớm, gom một lượt.
- Mỗi câu tự đứng được, người đọc không cần mở tệp nào.
- Claude Code: dùng công cụ AskUserQuestion, tối đa 4 câu, mỗi câu 2–4 lựa chọn, khuyến nghị đặt đầu.
- CLI khác: in khối dưới rồi dừng chờ.

```
**D1 · Trả muộn có tính phí không** — `Loan` quá hạn hiện chỉ cảnh báo; tính phí sẽ đổi màn hình của `Member`.
1. Có, tính theo ngày (khuyến nghị)
2. Không, giữ cảnh báo
```

Có câu trả lời thì ghi bằng `flow plan decide <slug> <Dn> "<lựa chọn>"`. Xin duyệt plan cũng trên chat, tóm tắt tối đa 10 dòng.
