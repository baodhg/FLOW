# Tệp ràng buộc dự án `blender-craft.md`

Skill dùng chung không mang số liệu của dự án nào. Mỗi dự án đặt một tệp `blender-craft.md` ở gốc repo hoặc cạnh thư mục tài sản, commit cùng mã để mọi người và mọi agent đọc được. Thiếu mục nào thì hỏi người dùng, rồi điền vào tệp.

## Các mục

| Mục | Ghi gì | Ví dụ |
|---|---|---|
| Engine đích | Engine, phiên bản, cách nạp mô hình | Godot 4, nạp GLB qua importer |
| Blender | Phiên bản tối thiểu | 4.2 |
| Trục và hướng | Trục lên, mặt trước của món, hướng ngồi | Blender +Z lên, mặt trước +X |
| Đơn vị và lưới | Mét, cỡ ô, món phải chạm mép ô hay cân tâm | ô 1 m, module cân tâm |
| Tệp gốc | Script sinh hay `.blend`, thư mục, ai được sửa | `art/scripts/*.py` sinh `art/blend/*.blend` |
| Bảng màu | Đường dẫn JSON cho `Palette.from_json`; màu nằm ở khoá `look` của tệp đó hay engine áp màu lúc chạy | `palette.json`, màu ở `look` |
| Tên | Quy ước tên món, biến thể, điểm neo, hộp va chạm | `crate_01`, `crate_01__handle` |
| Ngân sách | Trần tam giác theo món hoặc bộ, lời gọi vẽ | đồ nhỏ 800 tam giác |
| Lệnh | Sinh, sinh xem thử, xuất, kiểm, mở chỗ xem | `make art PREVIEW=1` |
| Cổng | Lệnh nào phải xanh trước khi commit, trước khi mở PR | `make art-check` |
| Chỗ xem | Trang hoặc cảnh xem riêng từng món, cách mở đúng món và góc; dự án web chưa có thì `view_glb.mjs` | cảnh `viewer.tscn`, tham số `--item crate_01` |
| Bộ đèn | Tên các bộ đèn và nơi khai | `studio`, `dusk` |
| Tiêu chí | Đường dẫn bảng tiêu chí riêng nếu có | `docs/art/criteria.md` |
| Duyệt | Ai duyệt bằng mắt, cần ảnh gì trong PR, chiều cao người đối chứng | trưởng nhóm mỹ thuật; 3 góc; người 1,75 m |
| Gu đã chốt | Điều người dùng đã bác hoặc đã chọn về kiểu dáng | đường cong mềm, tránh góc nhọn |

## Mẫu

```markdown
# blender-craft

- Engine: Godot 4, GLB
- Blender: 4.2
- Trục: +Z lên trong Blender; mặt trước +X
- Lưới: ô 1 m, module cân tâm ô
- Tệp gốc: script trong `art/scripts/`, chạy `make art`
- Bảng màu: `art/palette.json`
- Ngân sách: đồ nhỏ 800, đồ lớn 4 000 tam giác
- Cổng: `make art-check` và `glb_audit` trên mọi tệp trong `art/export/`
- Chỗ xem: cảnh `viewer.tscn` với `--item <tên>`
- Duyệt: người dùng duyệt bằng mắt từng món trước khi nhân bộ
- Gu: đường cong mềm; màu ấm
```
