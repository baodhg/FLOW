---
name: blender-craft
description: Dùng khi dựng, sửa, xuất hoặc nghiệm thu mô hình 3D bằng Blender cho game hay trang web — khối xám, vật liệu, nướng bóng, xuất glTF/GLB, soát lỗi hình học, đưa người dùng duyệt bằng mắt. Người dùng hay nói "dựng mô hình", "làm món 3D", "Blender", "xuất glb", "mặt bị đen", "nhấp nháy", "z-fighting", "nghiệm thu mô hình".
---

# blender-craft — dựng và nghiệm thu mô hình 3D

## Soát GLB trước khi đưa ai xem

```
node <skill>/scripts/glb_audit.mjs model.glb [--max-tris N] [--strict-uv] [--assembled] [--json]
```

Mã thoát 0 là sạch, 1 là có lỗi, 2 là tệp không đọc được (ví dụ con trỏ Git LFS chưa tải).

| Lỗi | Nghĩa | Vì sao phải chặn |
|---|---|---|
| `flipped-winding` | Hai mặt kề nhau quấn cùng chiều, một mặt quay ngược | Three.js vẽ đen hoặc mất mặt; render Workbench của Blender không lộ |
| `inside-out` | Vỏ kín có thể tích âm, mọi mặt quay vào trong | Như trên; mặt trong của vật rỗng nằm trong một vỏ dương thì không bị báo |
| `coplanar` | Hai mặt cùng phẳng, cùng hướng, chồng diện tích | Nhấp nháy khi camera di chuyển; ảnh tĩnh không thấy |
| `budget` | Vượt `--max-tris` | Giữ khung hình |
| `uv-range` | UV ngoài 0..1 (cảnh báo; lỗi khi `--strict-uv`) | Atlas bảng màu và lightmap đọc nhầm ô |

Mỗi node gốc là một món. Món trong tệp kit thường chồng nhau ở gốc toạ độ nên mặc định chỉ so trùng phẳng trong từng món; tệp là một cảnh đã ghép thì thêm `--assembled`. Mesh có tên chứa `collision`, `col`, `ucx` bị bỏ qua (`--ignore <regex>` để đổi).
