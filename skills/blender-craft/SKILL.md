---
name: blender-craft
description: Dùng khi dựng, sửa, xuất, nghiệm thu mô hình 3D bằng Blender. Hay nói "Blender", "xuất glb", "mặt bị đen", "z-fighting".
---

# blender-craft — dựng và nghiệm thu mô hình 3D

Nạp xong: chạy `flow mark blender-craft` một lần (im lặng, đếm lượt dùng; lỗi thì bỏ qua).

`<skill>` dưới đây là thư mục chứa tệp này.

## Trước khi dựng

1. Tìm tệp ràng buộc của dự án: `blender-craft.md` ở gốc repo hoặc cạnh thư mục tài sản. Đọc nó trước mọi thứ khác: trục, đơn vị, lưới, bảng màu, ngân sách, lệnh sinh và xuất, cổng kiểm, bảng tiêu chí, nơi đặt tệp gốc. Hợp đồng tệp: [project-binding.md](references/project-binding.md).
2. Không có tệp ràng buộc: hỏi người dùng một lượt, mỗi câu kèm lựa chọn — engine đích, trục lên và hướng mặt trước, ngân sách tam giác, bảng màu atlas hay texture, nơi đặt tệp gốc. Ghi câu trả lời thành tệp ràng buộc rồi mới dựng.
3. Đọc [pitfalls.md](references/pitfalls.md). Mỗi bẫy trong đó đã tốn nhiều vòng duyệt và không lộ trong render của Blender.

## Nguyên tắc

- Tệp gốc là script sinh hình (hoặc `.blend` nếu dự án chọn vậy). Chạy lại script phải ra cùng kết quả; không sửa tay tệp xuất.
- Chỉ học kỹ thuật từ ảnh, video, repo tham chiếu. Không chép mô hình, texture, cảnh; không kéo tài sản từ dịch vụ ngoài có giấy phép không rõ.
- Ảnh đích chỉ định hướng. Làm giống hệt ảnh đích mà thiếu thiết kế riêng là không đạt.
- Làm trọn một món mẫu tới khi được duyệt rồi mới nhân ra cả bộ.
- Xanh ở bộ kiểm chưa phải là đạt. Đạt là người dùng nhìn tận mắt và nói đạt.

## Quy trình bốn lớp

Mỗi lớp một lần duyệt. Không gộp hai lớp vào một lần xin duyệt.

| Lớp | Làm | Cổng trước khi đưa duyệt |
|---|---|---|
| 1. Khối xám | Tỷ lệ, bóng đen, bố cục; khối trơn, chưa màu, chưa nướng | Kích thước in ra khớp số đo; bóng đen đọc được từ xa; `glb_audit` sạch |
| 2. Vật liệu | Gán hàng màu hoặc texture, độ nhám kể chất liệu | Không còn mảng phẳng một màu lớn; UV trong ảnh; vật liệu đúng tên dự án |
| 3. Chi tiết | Vát cạnh, lớp sâu, gờ che mối nối, điểm neo | Ngân sách tam giác; không mặt trùng phẳng; điểm neo đúng tên |
| 4. Ánh sáng | Nướng AO tách món, phát sáng, xem dưới bộ đèn thật của engine | Không đen kịt, không quầng loang; xem [lighting-review.md](references/lighting-review.md) |

Bảng tiêu chí chấm từng lớp: [criteria.md](references/criteria.md). Dự án có bảng riêng thì dùng bảng của dự án.

## Công cụ

```
node <skill>/scripts/run_blender.mjs build.py [--open file.blend] [-- args...]
node <skill>/scripts/run_blender.mjs <skill>/scripts/render_views.py -- file.blend <object|*> out/prefix [--views front,side,top,iso] [--engine eevee] [--ref-height 1.75]
node <skill>/scripts/view_glb.mjs model.glb [--out shot.png] [--view iso|front|back|side|top] [--lighting studio|night]
node <skill>/scripts/glb_audit.mjs model.glb [--max-tris N] [--strict-uv] [--assembled] [--ignore từ,từ] [--json]
```

Chi tiết từng script (mã thoát, giới hạn của `glb_audit`, cờ của `view_glb`) và thư viện dựng hình `scripts/modeling/` (`kit`, `solid`, `Palette`, atlas màu): [tools.md](references/tools.md). Đọc trước lần dựng đầu tiên trong phiên.

Phác nhanh trên Blender đang mở qua socket: [sketching.md](references/sketching.md).

## Kiểm ở đầu nhận

Render của Blender không phải đích. Trước mỗi lần xin duyệt:

1. `glb_audit` trên tệp xuất, mã thoát 0.
2. Mở món trong engine đích ở một chỗ xem riêng từng món (lab), dưới bộ đèn thật của dự án, cùng góc với ảnh tham chiếu. Dự án web chưa có lab thì dùng `view_glb.mjs`, cả bộ đèn `studio` và `night`.
3. Ảnh duyệt tỷ lệ có hình người đứng cạnh (`--ref-height`, hoặc nhân vật của dự án).
4. So từng món cạnh ảnh tham chiếu, tự chấm theo bảng tiêu chí; món chưa đạt thì nói thẳng là chưa đạt.
5. Lập gói bằng chứng theo [scorecard.md](templates/scorecard.md) rồi mới đưa người dùng.

Cách đưa duyệt, câu hỏi cần kết luận và cách ghi kết luận: [acceptance.md](references/acceptance.md).

## Dừng lại hỏi người dùng khi

- Tệp ràng buộc thiếu một giá trị cần cho lớp đang làm.
- Muốn tăng ngân sách tam giác, đổi tên xương, tên món, tên điểm neo, hay đổi bảng màu dùng chung.
- Ảnh đích, issue hay plan mô tả một kiểu dáng mà lời người dùng trước đó đã bác.
- Sắp ghi đè một món đã được duyệt.
