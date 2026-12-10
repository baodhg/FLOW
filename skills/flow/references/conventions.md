# Quy ước của repo

Đọc từ `.flow/profile.json`, không mang từ repo khác sang. Mỗi giá trị có nguồn ở `_sources`. Thứ tự phân giải, lớp sau thắng lớp trước:

1. Mặc định trung tính
2. Sở thích người dùng ở `~/.agent-flow/user.json`
3. Quy ước đo được và tệp chỉ dẫn của dự án (`instructions`)
4. Điều người dùng chốt

| Khoá | Áp cho |
|---|---|
| `language.code` | Tên định danh, chuỗi trong mã |
| `language.team` | Mô tả PR, tên test, tài liệu lên repo |
| `language.user` | Chat, nội dung trong `.flow/` |
| `language.prose` | Tên cũ của `language.team`, chỉ đọc khi thiếu `team` |

| `branches` | Nghĩa |
|---|---|
| `protected` | Hook chặn đẩy thẳng, đẩy cưỡng bức và xoá nhánh; PR vào nhánh vẫn mở được |
| `ownerOnly` | Như `protected`, hook chặn thêm mở PR nhắm vào nhánh; merge vào nhánh để chủ dự án làm |

| `hygiene.comments` | Nghĩa |
|---|---|
| `off` | Không kiểm chú thích |
| `no-new` | Không thêm chú thích mới, chú thích cũ để yên |
| `unit` | Đơn vị bị chạm (hàm, khai báo) phải sạch chú thích |
| `file` | Tệp bị chạm phải sạch chú thích |

Chỉ dẫn máy đọc luôn được giữ ở mọi mức: build tag, lint directive, type-check directive, migration marker, đầu tệp mã sinh, shebang. Phép thử: bỏ đi thì công cụ đổi hành vi.

## Commit & PR

- Tiêu đề nói thay đổi cho người đọc, không nói tên tệp hay tên hàm. Ví dụ: `feat: let members renew a loan once`.
- Thân theo `commit.body`, kiểu theo `commit.style`, ngôn ngữ theo `commit.language`.
- Mô tả PR ngắn, lời thường, theo template của repo nếu có, không thì `<gói>/templates/pr-description.md`.
- Không nhắc harness trong mã, commit, PR.
- Kiểm bằng `flow commitmsg --message "…"` và `flow prmsg <tệp>`.
