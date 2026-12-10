# Công cụ của blender-craft

`<skill>` là thư mục chứa SKILL.md.

## Mục lục

- Script
- Thư viện dựng hình

## Script

- `scripts/run_blender.mjs` chạy Blender nền với `--factory-startup` và thoát khác 0 khi script Python lỗi; Blender tự nó trả 0 kể cả khi script nổ. Tìm Blender theo `BLENDER_PATH`, rồi bản mới nhất trong thư mục cài đặt của macOS hoặc Windows, rồi `blender` trên PATH.
- `scripts/render_views.py` render từng góc kèm dòng `SIZE x y z tris n`. Workbench nhanh, dùng để xem tỷ lệ và bóng đen; nó không lộ lỗi pháp tuyến hay ánh sáng. `--ref-height 1.75` dựng một hình người cao đúng số mét đó cạnh món để duyệt tỷ lệ (dòng `REF height`). `--engine eevee` giữ đèn của cảnh, cảnh không có đèn thì thêm một đèn khoá (dòng `LIGHTS`).
- `scripts/view_glb.mjs` là chỗ xem ở đầu nhận cho dự án chưa có lab: nạp GLB bằng three.js (phiên bản ghim trong `view_glb.mjs`, đổi bằng `--three`), chụp bằng Chrome chạy nền và in số đo phía engine (tam giác, lời gọi vẽ, vật liệu, mesh thiếu pháp tuyến). Bỏ `--out` thì in địa chỉ để mở bằng trình duyệt. Cần mạng để tải three.js; không có mạng thì `--three <thư mục>` trỏ tới gói three.js cục bộ (thư mục có `build/three.module.js`, ví dụ trong `node_modules`); không thấy Chrome thì đặt `CHROME_PATH`. Dự án có engine khác hoặc có lab riêng thì dùng chỗ xem của dự án.
- `scripts/glb_audit.mjs` bắt mặt quấn ngược (`flipped-winding`), vỏ lộn mặt (`inside-out`), mặt trùng phẳng chồng nhau (`coplanar`), vượt ngân sách, UV ra ngoài ảnh. Mã thoát 0 sạch, 1 lỗi, 2 không đọc được tệp hoặc tham số sai. Giới hạn: `coplanar` chỉ xét mặt vuông với trục, mặt nghiêng không được kiểm; vỏ có cạnh dùng chung bởi hơn hai mặt bị bỏ qua khi đo lộn mặt và hiện cảnh báo `non-manifold`; vỏ mỏng dưới 0,1 mm (hai mặt trùng nhau) không bị coi là lộn mặt. GLB nén Draco hay meshopt bị từ chối với mã 2 — soát bản xuất không nén. Cảnh báo `empty`, `unreadable` nghĩa là có mesh không được soát; gặp các cảnh báo này thì soi bằng mắt. Cảnh báo `buried` là vỏ kín nằm trọn trong vỏ khác của cùng mesh: không bao giờ được thấy, chỉ tốn tam giác; khối chỉ lòi ra một chút ở góc bo không bị bắt; với vỏ ngoài lõm, khối có thể bị báo dù một phần lộ ra, nên soi lại bằng mắt. Tệp kit đặt các món chồng ở gốc toạ độ nên mặc định chỉ so trong từng món; cảnh đã ghép thì thêm `--assembled`. Mesh có từ `collision`, `col`, `ucx` trong tên (tách theo `_`, `.`, `-`) bị bỏ qua; `--ignore helper,proxy` thay danh sách từ đó (chỉ chữ cái và chữ số).

## Thư viện dựng hình

Thư viện `scripts/modeling/` (chạy trong Blender, thêm thư mục này vào `sys.path`):

```python
import kit, solid
from palette import Palette
palette = Palette.from_json('palette.json')           # hoặc Palette(['body', 'metal', 'soft', 'seam'], ['glow'])
surface, glow = kit.palette_materials(palette)         # hai vật liệu atlas dựng từ khoá look
part = kit.HeroPart('crate', palette)
solid.rbox(part, (0, 0, 0.3), (0.6, 0.6, 0.6), 'body', radius=0.02, segments=2)
part.loft(rings, lambda r, c: 'metal', levels=0, cut_row='soft', cutters=[{'center': (0, 0, 0.6), 'size': (0.1, 0.6, 0.1)}])
part.tube([(x, y, 0.27) for x, y in kit.rounded_rect(0, 0, 0.16, 0.14, 0.03)], 0.012, 'metal', sides=8, closed=True)
part.channel_cushion((0, 0, 0.725), (0.36, 0.34, 0.05), 'soft', grooves=4, groove_depth=0.007, groove_row='seam')
ob = kit.finish_hero(part, collection, [surface, glow])
kit.bake_isolated(scene, collection, {'crate': ob}, surface, 'kit-lightmap', 0.6, ground_for=lambda name: name != 'road')
kit.anchor(ob, 'seat', collection, (0, -0.24, 0.45))
```

`channel_cushion` dựng đệm chần rãnh liền một tấm: tâm và kích thước như hộp, rãnh nông chạy theo trục Y, mặt trong rãnh mang hàng `groove_row` để đường chỉ hiện dưới đèn. Đáy giữ phẳng để đặt lên khung; `radius` bị kẹp theo kích thước. Kích thước hay bán kính không dương, rãnh chồng nhau, sâu quá nửa bề dày hay chạm góc bo thì báo lỗi thay vì dựng méo. Mọi khối kín dựng qua `loft`, `revolve`, `prism_x`, `tube` được quay mặt ra ngoài, bất kể profile đi lên hay đi xuống.

Màu không nằm trong hình học: mỗi mặt mang một hàng UV của bảng màu, vật liệu tra màu theo hàng. Khoá `look` trong `palette.json` cho mỗi hàng `color` (một mã hex, hoặc danh sách mã thành dải màu chạy theo trục u), `roughness`, `metallic`:

```json
{ "palette": { "surface": ["body", "metal"], "glow": ["strip"] },
  "look": { "body": { "color": ["#3a2a20", "#4a3628"], "roughness": 0.8 },
            "metal": { "color": "#8a9096", "roughness": 0.3, "metallic": 1 },
            "strip": { "color": "#40e0ff" } } }
```

`kit.palette_materials` dựng hai vật liệu `surface` và `glow` từ hai ảnh atlas (màu; độ nhám và kim loại), nên cả món chỉ tốn hai lời gọi vẽ. Không tạo mỗi hàng một vật liệu, và không đổi `material_index` sau `finish_hero`. Dự án áp màu ở engine (ghi trong tệp ràng buộc) thì vẫn dùng hai vật liệu này để xem trong Blender; engine thay atlas bằng màu của nó.

Mặt do cutter boolean tạo ra nhận hàng `cut_row` (mặc định `soft`), nên hàng đó phải có trong bảng màu. Đặt biến môi trường `ASSET_PREVIEW=1` để `bake_isolated` bỏ bước nướng và gắn ảnh trắng 16×16: phác dáng trong vài giây thay vì vài phút. Tên ảnh mang đuôi `-preview` để cổng kiểm của dự án chặn được bản xem thử bị commit.
