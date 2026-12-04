# Tệp ràng buộc dự án `blender-craft.md`

Skill dùng chung không mang số liệu của dự án nào. Mỗi dự án đặt một tệp `blender-craft.md` ở gốc repo hoặc cạnh thư mục tài sản, commit cùng mã để mọi người và mọi agent đọc được. Thiếu mục nào thì hỏi người dùng, rồi điền vào tệp.

## Các mục

| Mục | Ghi gì | Ví dụ |
|---|---|---|
| Engine đích | Engine, phiên bản, cách nạp mô hình | three.js r170, GLB nạp bằng GLTFLoader |
| Blender | Phiên bản tối thiểu | 5.2 |
| Trục và hướng | Trục lên, mặt trước của món, hướng ngồi | Blender +Z lên, mặt trước −Y |
| Đơn vị và lưới | Mét, cỡ ô, món phải chạm mép ô hay cân tâm | ô 2 m, module chạm mép |
| Tệp gốc | Script sinh hay `.blend`, thư mục, ai được sửa | `pipeline/*.py` sinh `source/*.blend` |
| Bảng màu | Đường dẫn JSON cho `Palette.from_json`, hoặc texture | `palette.json` |
| Tên | Quy ước tên món, biến thể, điểm neo, hộp va chạm | `<ô>_<biến thể>`, `<món>__<neo>` |
| Ngân sách | Trần tam giác theo món hoặc bộ, lời gọi vẽ | ghế 8 000 tam giác |
| Lệnh | Sinh, sinh xem thử, xuất, kiểm, mở chỗ xem | `pnpm assets:generate <bộ> --preview` |
| Cổng | Lệnh nào phải xanh trước khi commit, trước khi mở PR | `pnpm assets:check` |
| Chỗ xem | Trang lab, đường dẫn sâu tới một món và một góc | `lab.html?part=<tên>&view=<góc>` |
| Bộ đèn | Tên các bộ đèn và nơi khai | studio, trong nhà, đêm |
| Tiêu chí | Đường dẫn bảng tiêu chí riêng nếu có | `docs/art-criteria.md` |
| Duyệt | Ai duyệt bằng mắt, cần ảnh gì trong PR | người dẫn dắt; 3 góc + ảnh đêm |
| Gu đã chốt | Điều người dùng đã bác hoặc đã chọn về kiểu dáng | thiết bị kiểu hiện đại, không retro |

## Mẫu

```markdown
# blender-craft

- Engine: three.js r170, GLB
- Blender: 5.2
- Trục: +Z lên trong Blender; mặt trước −Y; glTF −Z là mặt trước
- Lưới: ô 2 m, module chạm mép ô
- Tệp gốc: script trong `assets/pipeline/`, chạy `npm run assets:generate`
- Bảng màu: `assets/palette.json`
- Ngân sách: món nhỏ 1 500, ghế 8 000, cả bộ 15 000 tam giác
- Cổng: `npm run assets:check` và `glb_audit` trên mọi tệp trong `assets/exported/`
- Chỗ xem: `npm run assets:library`, `lab.html?part=<tên>`
- Duyệt: người dùng duyệt bằng mắt từng món trước khi nhân bộ
- Gu: phát sáng tiết chế; đồ neon là mô hình nhiều lớp
```
