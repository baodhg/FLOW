# Bẫy đã gặp khi sinh mô hình bằng script Blender

Mỗi dòng: dấu hiệu → nguyên nhân → cách né. Phần lớn không lộ trong Workbench mà chỉ lộ dưới đèn thật của engine.

## Hình học

- **Đệm ngồi bằng `pillow` bị nhọn và méo** → `pillow` phồng theo trục Y, làm cho đệm dựng đứng (tựa lưng) → đệm nằm ngang dùng `solid.rbox` bo cạnh hoặc `slab`; đệm chần rãnh dùng `channel_cushion`.
- **Đệm chần rãnh đọc như mấy ổ bánh mì xếp cạnh nhau** → dựng mỗi múi một khối rời, khe sâu tới đáy → một tấm liền, rãnh nông vài milimét (`channel_cushion`).

- **Mặt đen kịt trong three.js, Blender trông ổn** → loft tự viết quấn ngược chiều so với các hàm khác, pháp tuyến lật → giữ một chiều quấn cho mọi hàm; sau mỗi lần sinh chạy `glb_audit` (`flipped-winding`, `inside-out`).
- **Một tấm nghiêng úp xuống mà bộ kiểm xuất không bắt** → "xoay trục" bằng cách hoán hai toạ độ là phép phản chiếu, đảo chiều quay → dựng poly bằng hàm nhận pháp tuyến mong muốn (`oriented_poly`), đừng hoán toạ độ.
- **Chao đèn, bóng đèn tiện xoay bị lộn mặt** → profile của `revolve` đi từ trên xuống thì chiều quấn đảo → `add_cage` giờ tự quay khối kín ra ngoài theo thể tích có dấu; loft tự viết ngoài thư viện vẫn phải soát bằng `glb_audit`.
- **Khối hai vòng loft (tấm nghiêng) lộn mặt** → không có cạnh lỗi nào để bắt, chỉ thể tích có dấu âm → `glb_audit` đo thể tích có dấu của từng vỏ kín.
- **Viền bo trông như bị gọt, phình rồi lặng** → nội suy smoothstep giữa các mốc → dùng spline đơn điệu Fritsch–Carlson đi qua mốc (`smooth_table`).
- **Nhấp nháy ở mối nối khi camera di chuyển, ảnh tĩnh không thấy** → hai mặt cùng phẳng, cùng hướng, chồng diện tích (z-fighting), trong một món hoặc giữa hai module ghép → chỉ chạm mép, hoặc tách ≥ 2 mm cho chi tiết nổi trên mặt; trụ ốp không chạy hết chiều cao tới dải trần; `glb_audit` (và `--assembled` trên cảnh ghép).
- **Hai dải cùng cao độ chồng nhau** → cùng loại lỗi trên → tách bằng rãnh hoặc lệch cao độ.
- **Món kit và cảnh ghép dùng cùng tên ô** → tên ô dùng chung toàn bộ kit → không đặt trùng tên ô giữa hai kit.

## Vật liệu và UV

- **Mặt lật không hiện trong engine** → vật liệu xuất `doubleSided` vẽ cả mặt sau nên che lỗi mà `glb_audit` bắt → `kit.palette_materials` bật `use_backface_culling`; vật liệu tự dựng cũng phải bật.
- **Màu các hàng loang sang nhau khi nhìn xa** → mipmap trộn các hàng atlas → mỗi hàng cao 16 px; engine tự nạp atlas thì tắt mipmap cho ảnh đó.
- **Cảnh báo `More than one shader node tex image used for a texture` khi xuất** → hai ảnh atlas dùng chung một sampler `Closest` → vô hại với `palette_materials`; kiểm `metallicRoughnessTexture` trỏ ảnh `palette-orm` nếu nghi.

- **Mỗi hàng màu một vật liệu** → mỗi vật liệu một lời gọi vẽ, bảng màu mất tác dụng → `kit.palette_materials`, màu ở khoá `look`.

- **Boolean xong mất màu, mọi mặt về hàng đầu** → Boolean EXACT xoá chỉ số vật liệu của mặt khi khe vật liệu là `None` → gán vật liệu giữ chỗ thật cho mọi hàng (`row_material`); mặt do cutter tạo mang khe riêng `cut` rồi mới gán về hàng mềm; đừng nhận diện mặt cắt bằng hàng màu.
- **Màu lệch hàng sau khi xuất** → glTF lật trục V so với Blender: `v_gltf = 1 − v_blender`; tâm hàng là `(row + 0.5) / số hàng`.
- **Decal hiện một màu đặc** → UV của mặt phẳng decal bị gộp về một điểm khi không map riêng từng mặt → map ảnh theo từng mặt (`image_rect`).
- **Vật liệu dùng chung lệch giữa các tệp** → cùng tên vật liệu có bản sao trong nhiều tệp gốc → đổi ở mọi tệp, hoặc sinh từ một nguồn.

## Nướng bóng

- **Bóng của món khác in lên mặt bàn** → nướng chung cả bộ → nướng từng món riêng, chỉ sàn làm vật cản (`bake_isolated`).
- **Mặt trên của món nằm đúng z = 0 nướng ra đen kịt** → mặt phẳng nền trùng mặt trên → tắt nền cho món đó bằng `ground_for`.
- **Mất bốn phút mỗi lần sửa dáng** → nướng thật mỗi vòng → `ASSET_PREVIEW=1` khi phác; sinh lại không cờ trước khi commit.

## Xuất glTF

- **GLB rỗng** → append đối tượng từ tệp gốc rồi xuất ngay → gọi `bpy.context.view_layer.update()` trước khi xuất.
- **Animation không có trong GLB** → trình xuất chỉ quét Action khi xương đã gắn sẵn một Action và slot → gắn clip đầu tiên trước khi xuất.
- **Lệnh xuất từ chối, hoặc engine thấy khác Blender** → modifier chưa apply (trừ Armature), transform chưa apply → apply trước khi xuất.
- **Món quay sai hướng trong engine** → Blender lấy +Z lên, glTF lấy +Y lên; mặt trước +Y trong Blender thành −Z trong glTF → ghi quy ước hướng vào tệp ràng buộc và giữ đúng.
- **Điểm neo không tìm thấy** → Empty xuất thành node con, engine tìm theo tên → đặt tên `<món>__<neo>` và tìm theo tên đó.
- **`--python-exit-code` thiếu** → script nổ mà Blender trả 0, pipeline xanh giả → luôn chạy qua `run_blender.mjs`.
- **`BLENDER_EEVEE_NEXT` không có** → tên engine đổi giữa các bản Blender (dòng 4.x từ 4.2 dùng `BLENDER_EEVEE_NEXT`, 5.x dùng lại `BLENDER_EEVEE`) → không gõ cứng; dò tập `enum_items` của `RenderSettings.engine` như `render_views.py`, hoặc render qua `render_views.py --engine eevee`.
- **Ảnh eevee tối đen** → cảnh không có đèn, chỉ màu nền thế giới → `render_views.py` giữ đèn của cảnh và tự thêm một đèn khoá khi không có đèn nào (in dòng `LIGHTS`).

## Trang xem trên web

- **Dải sáng xanh trong Blender thành vệt trắng trong engine** → màu phát sáng nhân cường độ lớn hơn 1 rồi qua ánh xạ tông bị cháy về trắng → cường độ 1, màu bão hoà; kiểm bằng `view_glb.mjs` chứ không bằng ảnh Blender.

- **Số lời gọi vẽ chỉ đếm pass cuối** → `renderer.info` tự reset mỗi pass → `autoReset = false` và `reset()` trước `composer.render()`.
- **Phần tử có `hidden` vẫn hiện** → CSS `display` thắng thuộc tính `hidden` → thêm `[hidden] { display: none }`.
- **Màn hình này sáng thì màn hình khác cũng sáng** → dùng chung một material cho mọi instance → material riêng cho phần đổi trạng thái, và giải phóng nó khi bỏ instance.
