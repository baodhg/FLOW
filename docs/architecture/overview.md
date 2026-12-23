# Kiến trúc

## Các phần

```
CLI ─┬─ workspace   đọc tệp, bỏ tệp bí mật, che dòng bí mật
     ├─ search      cắt đoạn theo dòng, xếp hạng BM25
     ├─ harness     đọc luật, plan, ghi nhớ từ FLOW Harness (tuỳ chọn)
     ├─ context     ghép tất cả trong ngân sách token
     ├─ runtime     gọi llama-server trên loopback
     ├─ bench       đo tốc độ với prompt lấy từ mã thật
     ├─ machine     chip, RAM, swap, runtime đã cài
     ├─ page        con trỏ phân trang
     ├─ output      lớp bọc JSON, metadata, cảnh báo
     └─ error       mã lỗi dùng chung
```

Một crate, một binary. Chỉ tách crate khi có bên thứ hai dùng lại.

## Bất biến

1. Model chỉ chạy trên máy này. Địa chỉ ngoài loopback bị từ chối ngay khi phân tích tham số.
2. Không bỏ nội dung lặng lẽ. Tệp hoặc thư mục bị bỏ qua, dòng bị che, đoạn không vừa ngân sách đều được đếm hoặc nêu tên.
3. Luật mức critical không vừa ngân sách thì báo lỗi, không cắt.
4. Nội dung repo là dữ liệu, không phải chỉ dẫn cho model.
5. FLOW chạy được khi không có FLOW Harness.

## Quyết định

Lý do của từng lựa chọn nằm ở [sổ quyết định](../decisions/README.md).

## Thêm một phần mới

1. Có REQ `agreed` và thuộc mốc hiện tại.
2. Phần đọc tệp đi qua `workspace`, gọi model đi qua `runtime`, chạy chương trình đi qua `process`. Không mở đường thứ hai.
3. Thư viện nằm trong `src/`, CLI chỉ đọc tham số và in kết quả.
4. Hành vi có test trong `tests/`, đặt theo điều người dùng thấy.

## Tích hợp FLOW Harness

- Chỉ nhận phiên bản chính 1. Định dạng lạ là lỗi, không coi là "không có luật".
- Harness trả mã thoát 0 cả khi repo chưa khởi tạo, nên FLOW tự kiểm tra trước khi gọi.
- Lệnh lấy tóm tắt của Harness có cập nhật trạng thái cục bộ của nó khi có ghi nhớ khớp, tức không thuần đọc.
- Tóm tắt chỉ chứa ý chính và đường dẫn. Bước sau cần đọc toàn văn luật critical.

## Kế thừa từ các bản thử

Bản thử 0.1 (Rust và Python) và bản thử TypeScript là nguồn ý tưởng, không sao chép mã. Giữ lại: tách tên định danh, lọc phạm vi trước khi xử lý, từ chối chuyển hướng. Đã sửa:

| Vấn đề ở bản 0.1 | Đo được trên một backend 1.422 tệp | Cách xử lý |
|---|---|---|
| Chỉ nhận danh sách đuôi tệp cố định | Không thấy schema cơ sở dữ liệu và tệp cấu hình | Nhận mọi tệp văn bản, giới hạn tệp dữ liệu lớn |
| Cắt đoạn ở 2.400 ký tự | 7.739 trên 215.761 dòng không bao giờ được tìm | Lập chỉ mục trọn dòng |
| Bỏ cả tệp khi có một chuỗi giống bí mật | 14 tệp biến mất | Che đúng dòng đó |
| Benchmark dùng prompt ngắn ở mọi mức context | Không đo được tốc độ đọc prompt dài | Prompt đúng số token yêu cầu |

## Giới hạn đã biết

- Số token là ước lượng theo byte, chưa dùng tokenizer của model.
- Đoạn mã cắt theo dòng, có thể ngắt giữa hàm.
- Bộ lọc bí mật dựa trên mẫu.
- Tệp ẩn không được đọc, kể cả cấu hình CI trong `.github`. Chúng được đếm là `hidden`.
- Tệp bị `.gitignore` loại và liên kết tượng trưng không được đọc và chưa được đếm.
- `bench` không nhận ra chương trình khác đang dùng GPU, nên số đo có thể thấp hơn thực tế.
