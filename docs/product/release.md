# Phát hành

Cách đánh số và các bước tạo bản phát hành ở [ADR-0017](../decisions/ADR-0017-versioning-and-releases.md). Tài liệu này nói phát hành cái gì, phải kiểm những gì trước khi công khai và còn thiếu gì.

## Phạm vi

Người dùng chốt ngày 2026-12-31 cho các bản tiếp theo, tới khi có quyết định khác:

| Nền tảng | Desk | `flow-local` | Mức hỗ trợ |
|---|---|---|---|
| macOS, Apple silicon | Có | Có | Hỗ trợ. Mới thử trên macOS 27.3 |
| Ubuntu, x86-64 | Chưa thử | Có | CLI được CI dựng và thử mỗi PR |
| Mac Intel | Chưa thử | Chưa thử | Không cam kết |
| Windows | Chưa thử | Chưa thử | Không cam kết |

- **Tệp phát hành:** chỉ mã nguồn của tag, do GitHub tự đóng gói. Không đính kèm app hay binary.
- **Nguồn gốc:** tag tạo từ commit phát hành trên `main`, dựng bằng `Cargo.lock` và `package-lock.json` trong repo.
- **Kiểm toàn vẹn:** người dùng đối chiếu commit của tag. Chưa có binary nên chưa có tệp hash để tải.
- **Cài và cập nhật:** dựng từ mã nguồn theo README. Desk chỉ báo có bản mới, không tự tải hay cài ([ADR-0018](../decisions/ADR-0018-desk-update-check.md)).
- **Lùi bản:** chuyển về tag cũ rồi dựng lại.

### Phiên đang chạy khi đổi bản

| Đổi | Phiên đang chạy |
|---|---|
| Giữa hai bản có tiến trình giữ phiên, lên hoặc xuống | Chạy tiếp và được nối lại, theo [bảng khả năng](../decisions/ADR-0028-session-host.md#tương-thích-giữa-các-bản) |
| Từ `v0.2.0` lên | Dừng khi thoát `v0.2.0`, vì bản đó chưa có tiến trình giữ phiên. Xong việc rồi hãy đổi |
| Xuống `v0.2.0` | `v0.2.0` không thấy phiên đang chạy. Dùng "Dừng mọi agent và thoát" trước khi đổi |
| Đăng xuất, khởi động lại hoặc tắt máy | Dừng |

## Danh sách kiểm tra

Chép danh sách này vào PR `chore: release vX.Y.Z` và ghi kết quả từng mục. Mục nào không đạt thì chưa phát hành.

1. **Commit:** chọn một commit trên `main` và ghi mã đầy đủ. Mọi kiểm tra dưới đây chạy trên đúng commit đó. Ghi phiên bản Rust ở `rust-toolchain.toml` và Node.js ở `.nvmrc`; kết quả của `rustc --version` và `node --version` phải khớp.
2. **CI:** job Ubuntu xanh. Job macOS xanh, hoặc bị huỷ vì không có máy và đã chạy đủ lệnh trên máy Mac. `node .github/scripts/dependency_advisories.mjs` thoát với mã 0; mã 2 là chưa kiểm được, phải chạy lại.
3. **Dựng sạch:** clone mới vào thư mục trống, thư mục nhà và cache riêng. Chạy `npm ci` trong `ui/` rồi `node .github/scripts/release_bundle.mjs`; lệnh phải thoát 0.
4. **Dựng lại:** làm lại bước 3 ở đường dẫn khác, so SHA-256 từng tệp.
5. **Chạy thử:** mở app bằng thư mục nhà trống với một repo tạm; chạy `flow-local doctor` và `search`. Không có lỗi ra stderr.
6. **Đổi bản:** mở phiên bằng bản trước, thay app, kiểm mã phiên, PID và trạng thái shell. Lùi về bản trước rồi kiểm lại. Lặp lại một lần với app bị SIGKILL.
7. **Nhìn bằng mắt:** mở app đóng gói, chạy một agent và một terminal, soát diff.
8. **Tài liệu:** hai bản README, mô tả repo và ghi chú phát hành chỉ nói những gì đã kiểm ở trên.
9. **Điều còn mở:** đọc lại bảng dưới, cập nhật mục nào đã đổi.
10. **Duyệt:** người dùng duyệt riêng việc tạo tag và công khai. Không ai tự làm bước này.

## Diễn tập, 2026-12-31

Commit `45a04692b92fedfe6f218ad666e6250671c23508`, Apple M6, macOS 27.3, Rust 1.100.1, Node.js 24.24.0, Xcode 27.3, Tauri CLI 2.13.0. Không tạo tag hay bản phát hành.

| Bước | Kết quả |
|---|---|
| CI | [Ubuntu](https://github.com/baodhg/FLOW/actions/runs/52939889054) và macOS đạt, cùng một lượt |
| Dựng sạch | Đạt hai lần, 75 và 98 giây kể cả tải thư viện |
| Dựng lại | Mọi tệp giống nhau từng byte khi cùng đường dẫn |
| Chạy thử | App mở, không ghi lỗi; `doctor` và `search` chạy đúng |
| Đổi bản | `6c7f47fb` lên `45a04692` rồi lùi lại: cả hai shell giữ mã phiên, PID và biến môi trường; vẫn vậy khi app bị SIGKILL. Đóng xong không sót tiến trình hay socket |
| Nhìn bằng mắt | **Chưa làm**, vì màn hình đang khoá lúc diễn tập |

| Tệp | Cỡ | SHA-256 |
|---|---:|---|
| `FLOW.app/Contents/MacOS/flow-desk` | 20.376.576 byte | `0dd8396dac095af15eaec83ac3c0d651e0438a2bb225920f4bd5244ec9b994e5` |
| `FLOW.app/Contents/Info.plist` | | `1b96895c67361dc2b8dd2c379ccd6ce0162b95b7146e0e12ad48bb2f13fc6cb9` |
| `FLOW.app/Contents/Resources/icon.icns` | | `89e44b78fe20807975504085816742f968ffc4be23b204de2b0b8c25e2051da6` |
| `flow-local` | 5.293.008 byte | `89ccf1281d5d99d524b80ca17e9c79bc8b26b51988e45c42b4c6297e65bbf3c5` |

Hai app được mở ở nền bằng thư mục nhà riêng. Phiên do binary của gói cũ giữ, nhưng do chương trình thử mở chứ không bấm trong app, nên lượt này không kiểm đường mở qua `launchd`. Đường đó đã chạy trong lượt [ngủ qua đêm](../architecture/measurements.md#ngủ-qua-đêm-2026-12-31).

## Dựng ở hai đường dẫn, 2027-01-01

Hai bản sao cùng mã, một trong thư mục nhà và một ở `/private/tmp/flow-second-place`, mỗi bản dựng bằng `release_bundle.mjs` trong thư mục `target` riêng. Apple M6, macOS 27.3, Rust 1.100.1, Node.js 24.24.0, Tauri CLI 2.13.0. Hai lượt dựng dùng chung cache Cargo của máy.

| Cờ khi dựng | Đường dẫn máy dựng trong gói | Hai bản khác nhau |
|---|---|---|
| Chỉ đổi tiền tố đường dẫn | Không còn | 48 byte mỗi binary: UUID do linker đặt và phần chữ ký tính theo nó |
| Thêm `-Wl,-S` để linker bỏ thông tin gỡ lỗi | Không còn | Không khác byte nào |

| Tệp | Cỡ | SHA-256 ở cả hai đường dẫn |
|---|---:|---|
| `FLOW.app/Contents/MacOS/flow-desk` | 20.578.400 byte | `01ce46a3839efe5a53578349a04310e8b1ad84f9f5e29209ce574215d15beaab` |
| `FLOW.app/Contents/Info.plist` | | `1045130e40be7fa5b84e8430813b6bf09ec2ce7ee0256ac2f7569b8cd89d6410` |
| `FLOW.app/Contents/Resources/icon.icns` | | `89e44b78fe20807975504085816742f968ffc4be23b204de2b0b8c25e2051da6` |
| `flow-local` | 5.293.088 byte | `a2bd232b24d19e2d59038e69e5f20648485f8c81270c1a36019a8d70ca252f14` |

Lệnh dựng thường trong README không đổi tiền tố, nên app tự dựng để dùng vẫn chứa đường dẫn của máy. Đừng gửi app đó cho người khác.

## Điều còn mở

| Việc | Vì sao chưa phát được app | Cần gì |
|---|---|---|
| Ký Developer ID và notarize | App dựng ra chỉ có chữ ký do linker tạo, cả gói chưa được ký; macOS từ chối khi kiểm bằng `spctl` | Tài khoản Apple Developer, bước ký và kiểm theo ADR-0017 |
| Bản macOS tối thiểu | Người dùng chốt 11.0 ngày 2027-01-01 vì đó là mức thấp nhất binary nhận (`minos` 11.0). `release_bundle.mjs` dừng khi `Info.plist` và binary ghi khác nhau. Mới thử trên 27.3 | Thử trên một máy chạy đúng 11.0 |
| Mac Intel | Chưa dựng, chưa thử | Quyết định có hỗ trợ hay không, và máy để thử |
| Desk trên Linux, FLOW trên Windows | Chưa thử | Quyết định riêng |
| Cài bản mới ngay trong Desk | REQ-044 mới là đề xuất | Người dùng chốt REQ-044 sau khi ký được |
