# Phác dáng trên Blender đang mở qua socket

Dùng khi đang tìm dáng một món mới: gửi Python vào Blender có giao diện, chụp viewport trong vài giây, lặp tới khi ưng, rồi viết lại thành hàm trong script sinh của dự án. Bản phác không bao giờ thành tệp gốc.

## Cài một lần

1. Cài `uv` bằng bộ cài chính thức; `uvx --version` in ra phiên bản.
2. `uvx mcp-for-blender install-addon` chép addon vào thư mục addon của người dùng Blender.
3. Bật addon: `blender --background --python-expr "import bpy; bpy.ops.preferences.addon_enable(module='blender_mcp'); bpy.ops.wm.save_userpref()"`, hoặc bật tay ở Preferences → Add-ons.
4. Nối vào agent đang dùng như một máy chủ MCP chạy `uvx mcp-for-blender`, đặt `DISABLE_TELEMETRY=true`. Ví dụ Claude Code: `claude mcp add blender -e DISABLE_TELEMETRY=true -- uvx mcp-for-blender`.

## Mỗi lần phác

1. Mở Blender có giao diện. Addon mở socket `127.0.0.1:9876`. Lưu việc đang làm trước, vì mã gửi vào chạy với toàn quyền.
2. Viết bản phác thành tệp Python ngoài repo: xoá cảnh, dựng khối, đặt camera.
3. Gửi mã bằng công cụ MCP `execute_blender_code` rồi chụp bằng `get_viewport_screenshot`; hoặc gửi thẳng JSON `{"type": "execute_code", "params": {"code": "..."}}` qua socket TCP.
4. Xem ảnh, sửa, chạy lại.
5. Ưng dáng thì viết lại thành hàm dùng `kit.HeroPart` và `solid`, sinh lại bằng lệnh của dự án, chạy `glb_audit`, xem trong lab.

## Ranh giới

- Chỉ phác và nhìn. Không lưu `.blend` phác vào thư mục tệp gốc; không chép nguyên mã phác vào script sinh.
- Không dùng các lệnh kéo tài sản từ dịch vụ ngoài (`generate_3d`, `search_assets`, `import_asset`): giấy phép không rõ.
- Socket không có xác thực. Chỉ mở trên máy cá nhân.

## Khi hỏng

| Dấu hiệu | Thường do | Xử lý |
|---|---|---|
| `ECONNREFUSED` cổng 9876 | Blender chưa mở có giao diện, addon chưa bật | Mở Blender, kiểm addon |
| Không trả lời sau 2 phút | Mã treo hoặc hộp thoại chặn Blender | Đóng hộp thoại, rút ngắn mã |
| Ảnh sai góc | Viewport không nhìn qua camera | Đặt `region_3d.view_perspective = 'CAMERA'` cho vùng `VIEW_3D` |
| `spawn uvx ENOENT` trong ứng dụng có giao diện | Ứng dụng không thấy PATH của terminal | Ghi đường dẫn đầy đủ tới `uvx` |
