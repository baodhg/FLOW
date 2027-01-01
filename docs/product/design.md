# Thiết kế giao diện

Giao diện của FLOW trông ra sao và hoạt động thế nào. Trạng thái: dấu ấn, ngôn ngữ hình khối và bố cục Workspace đã duyệt ngày 2026-12-24. Desk đã có Workspace, Tổng quan và Cài đặt; phần nào còn dữ liệu mẫu ghi ở [kiến trúc](../architecture/overview.md#desk). Yêu cầu ở REQ-022, REQ-023, REQ-024 và REQ-030 tới REQ-033; lý do chọn công nghệ ở ADR-0010 và ADR-0014.

## Ba nơi, hai giao diện

| Nơi | Là gì | Đọc mã của người dùng |
|---|---|---|
| Localhost | `flow-local ui` mở giao diện làm việc trong trình duyệt | Có, chỉ đọc |
| Desk | Ứng dụng bọc cùng giao diện làm việc đó, thêm terminal và agent | Có; FLOW chỉ đọc, terminal và agent do người dùng chạy thì ghi được |
| Trang giới thiệu | Trang công khai: FLOW là gì, số đo, cách cài | Không |

## Nguyên tắc

1. **Ruột phẳng, vỏ mềm.** Mã, bảng và số đo nằm trên nền đặc, tương phản cao. Phần bấm được có độ sâu theo mục [Độ sâu](#độ-sâu). Kính mờ chỉ dùng cho thanh điều hướng nổi của trang giới thiệu. Khối 3D mềm chỉ dùng cho nhận diện.
2. **Kết luận luôn đi cùng minh chứng.** Hai phần thấy được cùng lúc trong hai nhóm tab, bấm trích dẫn là tới đúng dòng.
3. **Không giấu phần bị bỏ.** Số tệp bỏ qua, số dòng bị che và phần bị loại luôn có chỗ trên màn hình.
4. **Việc cần người dùng quyết đứng đầu.**
5. **Mỗi màu một nghĩa.** Màu không đứng một mình, luôn kèm chữ hoặc hình.
6. **Người dùng là dev.** Màn hình theo quy ước của VS Code và Orca, không có câu chữ giải thích thứ cơ bản. Số đếm viết gọn như `+4 −5`, `1/2`; trạng thái là chữ cái hoặc icon. Phần bị bỏ hay bị che vẫn được nêu tên, dưới dạng nhãn gập được.

## Nguồn tham khảo và nghiệm thu UI/UX

Trước khi thiết kế, xác định việc người dùng cần làm và tìm thành phần tương ứng trong bộ UI của FLOW. Bố cục và thao tác tuân theo [quy chuẩn VS Code và Orca](#theo-quy-chuẩn-vs-code-và-orca). Ba nguồn sau chỉ dùng để tham khảo chi tiết thành phần và chuyển động. Ghi đường dẫn tới đúng mẫu, hành vi muốn giữ, điểm thay đổi và lý do trong bản gửi duyệt.

| Nguồn | Điều cần xem | Cách áp dụng trong FLOW |
|---|---|---|
| [affectUI — Agent Handoff](https://www.affectui.com/components/agent-handoff) | Người nhận biết phần ngữ cảnh nào đi tiếp, phần nào bị bỏ bằng cách nào? | Cho xem nội dung và nêu rõ phần loại ra trước khi xác nhận. |
| [Kobra — Task List](https://kobra.systems/components/task-list) | Làm sao tìm lại nhiệm vụ và phân biệt các trạng thái khi quét danh sách? | Dùng hàng gọn, tên rõ, trạng thái có chữ hoặc biểu tượng. Giữ lựa chọn khi mở chi tiết. |
| [Transitions.dev — Panel reveal](https://transitions.dev/transitions/panel-reveal/) | Người dùng có theo được vị trí mở và đóng của khung không? | Dùng [nhịp chuyển động của FLOW](#chuyển-động), giữ điểm tập trung khi đóng và thử với chế độ giảm chuyển động. |

Tự dựng bằng component, màu, chữ, độ sâu và chuyển động của FLOW. Không sao chép mã, nhập thư viện hoặc tải tài nguyên từ các trang mẫu lúc chạy. Nếu mẫu xung đột với tính dễ đọc, khả năng dùng bàn phím hoặc giới hạn tài nguyên, ưu tiên các ràng buộc của FLOW và ghi lại kết quả đo.

### Người dùng trực tiếp nghiệm thu

1. Dựng bản tương tác riêng có mã phiên bản. Ghi rõ dữ liệu mẫu, thao tác mô phỏng và phần chưa thử được. Dùng dữ liệu an toàn cho cả ảnh và bản thử.
2. **Xem ảnh.** Chụp từ chính bản đó theo thứ tự thao tác. Ghi bước, kích thước cửa sổ và giao diện sáng hoặc tối. Với Desk, dùng 1340 × 836 và 1024 × 768 làm mốc, thêm khung hẹp khi bố cục thay đổi. Bao phủ trạng thái ban đầu, lựa chọn, kết quả, hủy và các tình huống chờ, rỗng, lỗi hoặc bị chặn có liên quan.
3. **Tự thao tác.** Giao cùng phiên bản để người dùng thử bằng chuột và bàn phím, kiểm tra đường quay lại, giảm chuyển động và cách đặt lại. Mỗi ca có bước làm và kết quả mong đợi. Phân biệt kết quả kiểm tra của nhóm với ý kiến người dùng.
4. Ghi riêng kết quả xem ảnh và tự thao tác theo phiên bản, màn hình và phạm vi được duyệt. Chỉ đưa phần người dùng đã xác nhận qua cả hai bước vào sản phẩm. Khi sửa, đánh dấu phần thay đổi chờ duyệt lại và chụp lại các bước bị ảnh hưởng.

## Dấu ấn

Ba thanh phồng xếp dọc, dài ngắn khác nhau: vừa là chữ F, vừa là các dòng mã. Thanh giữa màu cam là dòng tìm thấy. Hình này là logo, là hình mở đầu trang giới thiệu, và lặp lại ở thanh ngữ cảnh: mỗi khối là một đoạn, khối xanh là đoạn được trích dẫn. Không thêm hình 3D khác.

## Độ sâu

Độ sâu nói một phần dùng để làm gì, không phải để trang trí.

| Tầng | Nghĩa | Dùng cho |
|---|---|---|
| Lõm | Chỗ để nhập, hoặc phần đang chờ | Ô tìm, rãnh cụm chuyển, thanh đo, việc đang chờ tới lượt |
| Nổi | Bấm được hoặc đang được chọn | Mục đang chọn, nút phụ, phím tắt, nhãn trạng thái |
| Vồng | Việc chính, mỗi vùng một nút | Nút chính, thông báo |

- Thẻ việc đang chờ có thêm vân chéo, để không chỉ dựa vào bóng.
- Dòng bị che hiện thành một khối lõm có vân chéo và ghi rõ số dòng.
- Bóng và chuyển sắc đứng yên, không chuyển động liên tục.

## Giao diện làm việc

Duyệt ngày 2026-12-24 theo bộ ảnh của màn Workspace. Có đúng hai kiểu bố cục:

| Kiểu | Dùng cho | Đầu trang | Vùng chính |
|---|---|---|---|
| Workspace | Mọi việc với mã, agent, diff và terminal | Không có tiêu đề màn | Bốn vùng quanh nhóm tab |
| Trang quản lý | Tổng quan, Cài đặt và các trang thống kê sau này | `PageHeader` | Một trang chiếm cả vùng chính |

Chức năng mới vào Workspace dưới dạng tab hoặc khung, không thêm màn riêng. Chỉ trang quản lý hoặc thống kê mới thành màn. Đổi màn không làm mất phiên, tab hay chỗ đang đứng.

### Theo quy chuẩn VS Code và Orca

- Vị trí, phím tắt và cách bấm theo VS Code; cây worktree và phiên agent theo Orca. Chỉ làm khác khi quy chuẩn đó không có thứ FLOW cần.
- Không có câu giải thích trong Workspace. Tên việc nằm trên nút hoặc tooltip, số đếm và chữ cái trạng thái đứng một mình.
- Mỗi phần chỉ có một nơi. Khung không lặp lại thứ tab đang hiện.
- Trạng thái là ký hiệu, không phải chữ, theo Orca; người dùng chốt ngày 2026-12-25. Rê chuột thì tooltip ghi trạng thái và chi tiết, bấm thì mở nơi xử lý. Nơi chạy của agent là ký hiệu: đám mây cho agent trên mây, máy cho agent tại máy; tooltip ghi "Gửi mã tới …" hoặc "Chạy tại máy". Ký hiệu có ở cây, danh sách agent, bảng tạo phiên, đầu tab, Cài đặt Agent và MCP; không còn nhãn chữ (người dùng chốt ngày 2026-12-26).
- Ký hiệu trạng thái agent: vòng xoay là đang chạy, bong bóng dấu hỏi màu cam là chờ bạn, dấu ✓ xanh là xong, ✕ đỏ là lỗi, gạch ngang là đã dừng, chấm giữa là đang chờ lệnh. Trạng thái đoán theo terminal thì ô trạng thái có viền nét đứt.
- Mốc thời gian trong danh sách viết ngắn như Orca: `vừa`, `3m`, `2h`, `4d`; tooltip ghi giờ đầy đủ. Phiên đang chạy tính từ lúc bắt đầu, phiên đã kết thúc tính từ lúc kết thúc.

### Workspace

| Vùng | Chứa |
|---|---|
| Thanh icon trái | Workspace, Tổng quan ở trên; Cài đặt ở đáy |
| Thanh bên | Ô Đi tới, nút đổi giữa cây Worktree, danh sách Agent và Lịch sử |
| Giữa | Nhóm tab: phiên agent, diff, tệp, terminal |
| Khung dưới | Terminal của worktree đang chọn, đầu ra agent chỉ đọc |
| Khung bên phải | Tệp, Tìm mã, Thay đổi, Nhận xét; đổi bằng thanh icon sát mép phải, chuông Thông báo ở đầu thanh này |
| Thanh trạng thái | Chạy suốt đáy ở mọi màn |

- Mọi nơi đều theo worktree đang chọn: khung bên phải, khung dưới và phiên agent mới.
- Vùng, cỡ và tab đang mở được nhớ theo từng thư mục cho lần mở sau.
- Cửa sổ dưới 765 px thì thanh bên thu về thanh icon, khung bên phải nổi lên trên vùng giữa.
- Chưa có tab nào thì vùng giữa có dấu ba thanh và các việc chính dạng nút kèm phím tắt.

#### Thanh icon

- Mỗi icon có tooltip ghi tên và phím tắt. Tooltip mở về phía trong màn hình.
- Icon đang chọn nổi lên. Bấm lại icon đang mở ở mép phải thì gập khung.
- Số nhận xét đang có hiện thành chip nhỏ ở góc icon Nhận xét.

#### Cây worktree

- Mỗi worktree có nhánh, số tệp thay đổi và nút `+`. Hơn một agent đang chạy trong một cây thì có icon agent kèm số.
- Dòng worktree nêu nhánh lệch với upstream: `↑2 ↓1` khi còn commit chưa đẩy hoặc chưa kéo, `local` khi nhánh chỉ có trên máy (đã đẩy mà chưa đặt upstream thì so với nhánh cùng tên trên remote), `gone` khi nhánh remote đã bị xoá. Khớp với upstream hoặc repo không cây nào theo nhánh remote thì không hiện gì. Tooltip ghi tên upstream. Số tính theo lần fetch gần nhất, Desk không tự fetch.
- Mỗi phiên một dòng: ký hiệu trạng thái, logo hãng, tên agent, ký hiệu nơi chạy và mốc thời gian. Tooltip của dòng ghi trạng thái, câu agent đang hỏi, nguyên nhân lỗi, nhà cung cấp và lý do nếu trạng thái là đoán. Cây đổi nhánh thì thêm dòng nhánh có chấm cam, như `main → feat/x (2) → main`; số trong ngoặc là số commit ở nhánh đó, rebase hiện là `rebase lên main`. Dòng dài tối đa ba hàng, tooltip có đủ.
- Cây chỉ có một phiên thì dòng nhánh nằm trong phiên đó. Hơn một phiên thì nằm ngay dưới worktree, không gán cho agent nào.
- Bước git chưa nhận ra hiện thành nhãn "1 chưa rõ". Không đọc được lịch sử thì có nhãn "Chưa đọc được", tooltip nêu nguyên nhân.
- Worktree Desk không được đọc thì hiện mờ, tooltip nêu lý do và đường dẫn.
- Nút `+` mở bảng ngay cạnh cây: "Worktree mới" được chọn sẵn, "Chạy tại đây" phải chọn lại mỗi lần. `Enter` là chạy.
- Phiên đã xong hoặc dừng mà thay đổi của cây chưa được nghiệm thu thì cuối dòng phiên có icon diff màu vàng, ở cả cây và danh sách Agent, mỗi cây một icon. Tooltip nêu phần còn thiếu: "Chưa ghi nhận kiểm tra", "Chưa duyệt diff" hoặc lỗi đọc tệp. Bấm thì mở diff của cây và khung Nhận xét. Đây là ký hiệu trên dòng phiên, không phải hộp riêng; phiên lỗi và đang chờ đã có ký hiệu trạng thái và Hộp tin. Người dùng chốt ngày 2026-12-26 theo quy ước ký hiệu.
- Thanh bên gập thì còn icon worktree và icon trạng thái phiên.

#### Hoạt động

Người dùng duyệt ngày 2026-12-25. Đi theo REQ-032.

- Thanh bên có nút đổi giữa "Worktree", "Agent" và "Lịch sử", cạnh đó là nút Đọc lại. Mở Desk thì là Worktree. Có phiên đang chờ, lỗi hoặc cần review thì icon ở "Agent" có chấm cam.
- "Lịch sử" xếp phiên cũ theo ngày, có ô tìm không dấu; chân danh sách nêu nguồn đọc và số tệp bị bỏ qua, bấm vào thì hiện tên và lý do. Bấm một phiên thì mở tab chỉ đọc. Nếu phiên còn mở, dòng trong danh sách và đầu tab hiện cùng ký hiệu trạng thái như ở tab agent. Nút chính "Mở phiên" đưa về đúng phiên đó, kể cả khi đã xong lượt. Phiên kết thúc giữ nút "Tiếp tục". Không tiếp tục được thì nút mờ, tooltip nêu lý do. Desk nhận diện phiên theo họ CLI và mã phiên do hook gửi. Khi chưa có mã từ hook, chỉ phiên đã tiếp tục được nhận diện theo mã gốc.
- "Agent" gồm phiên của mọi worktree, nhóm theo trạng thái: Đang chờ, Lỗi, Đang chạy, Đã dừng, Đã xong. Nhóm rỗng không hiện, nhóm nào cũng gập được và có số phiên.
- Mỗi phiên có ký hiệu trạng thái, logo hãng, tên, repo, ký hiệu nơi chạy, mốc thời gian, dòng nhánh và số tệp. Nguyên nhân lỗi hoặc mã thoát nằm trong tooltip của dòng.
- Danh sách tệp chỉ mở sẵn ở phiên đang xem, hiện năm tệp mới đổi nhất, phần còn lại sau nút "Còn N". Tệp có chữ trạng thái như ở Thay đổi; tooltip có đường dẫn và giờ đổi.
- Bấm phiên thì mở tab agent. Bấm tệp thì mở diff của cây và cuộn tới tệp đó. Kiểu so sánh đang chọn không có tệp thì chuyển sang "Từ lúc bắt đầu"; vẫn không có thì thanh diff ghi "Không có … trong diff".
- Cây có hơn một phiên thì số tệp có nhãn "ước đoán". Tệp gán cho nhiều phiên hiện dưới từng phiên, kèm icon agent và số phiên; tooltip nêu tên các phiên kia.
- Tệp đổi khi không có agent nào chạy, tệp đã bẩn từ trước và tệp của phiên đã đóng nằm ở nhóm "Không gán agent", chia theo worktree.
- Tệp không nêu tên thì đếm ở "Không hiện N". Số này tính cho cả cây: cây có một phiên thì nằm dưới phiên đó, cây có nhiều phiên thì nằm ở "Không gán agent".
- Không đọc được tệp đã đổi thì phiên hiện nguyên nhân thay cho số tệp. Chưa có phiên nào thì ghi "Chưa có agent".

#### Hộp tin

Người dùng duyệt ngày 2026-12-25. Đi theo REQ-035.

- Chuông Thông báo là icon ở đầu thanh icon bên phải, trên các icon khung, có số mục chưa đọc trong chấm đỏ ở góc trên. Hộp tin đang có lỗi thì chuông có dấu ✕, mở ra thấy nguyên nhân.
- Bảng mở sang trái, sát chuông, đóng khi bấm ra ngoài hoặc `Esc`. Lọc theo Tất cả, Chờ bạn, Xong, Lỗi; mới nhất ở trên. Đáy bảng ghi số chưa đọc và số mục cũ đã bỏ.
- Mỗi mục có ký hiệu loại, tên agent, repo và thư mục cây, mốc thời gian ngắn; chưa đọc thì có chấm cam. Bấm mục thì mở tab agent và đánh dấu đã đọc. Phiên không còn thì mở diff của cây; cây cũng không còn thì chỉ đánh dấu đã đọc.
- Mục mới hiện thành thông báo nổi ở góc dưới bên phải trong 6 giây, tối đa ba thẻ, ở mọi màn. Đang nhìn đúng tab của phiên đó thì mục vào thẳng trạng thái đã đọc, không hiện thẻ.
- Bật tắt theo loại và theo worktree ở Cài đặt, Giao diện. Đã tắt thì không sinh mục.

#### Nhóm tab

- Chia sang phải hoặc xuống dưới. Kéo tab sang nhóm khác, hoặc thả vào mép một nhóm để tạo nhóm mới; chỗ sẽ thả được tô xanh minh chứng.
- Tab diff và tab tệp mang tên nhánh hoặc tên tệp. Tab agent và terminal có thêm tên worktree, chữ nhạt.
- Tệp mở từ khung Tệp hoặc kết quả tìm là tab xem tạm, tên in nghiêng, được thay bằng tệp mở sau. Bấm đúp thì giữ lại.
- Tab agent có trạng thái, logo hãng, ký hiệu nơi chạy, nhánh, thời gian và nút Dừng. Worktree có lệnh cài đặt thì thanh có chip terminal kèm ký hiệu trạng thái; bấm chip mới mở log. Bấm Dừng thì phiên hiện "Đã dừng" với icon gạch ngang, không hiện là lỗi. Phiên đã dừng thì có Xoá worktree nếu FLOW tạo cây đó, không thì có Đóng phiên. Cây còn thay đổi thì hỏi lại và nêu số tệp.
- Đóng cửa sổ, `⌘Q`, "Thoát FLOW" và thoát từ Dock không hỏi: agent và terminal chạy tiếp, mở lại thì nối lại đúng tab. Chỉ hỏi khi còn agent đang xếp hàng, chờ setup hoặc lệnh archive đang chạy, vì chúng cần Desk; nút đồng ý là "Huỷ và thoát", nút kia là "Quay lại". Menu có "Stop All Agents and Quit" (`⌥⌘Q`), hỏi một lần rồi dừng mọi agent và terminal. Đăng xuất, khởi động lại và tắt máy thì phiên không giữ được, nên còn agent chạy thì Desk hỏi và máy chờ: "Dừng agent" thì đi tiếp, "Quay lại" thì huỷ. Mọi hộp gắn vào cửa sổ và trang vẫn cập nhật khi hộp đang mở. Đang có hộp khác mở thì macOS tự huỷ lần đăng xuất. Desk không gắn được câu hỏi này vào macOS hoặc không khôi phục được một phiên thì hiện hộp cảnh báo nêu nguyên nhân ngay lúc mở.

#### Khung bên phải

- **Màu icon tệp:** chỗ nào có chữ trạng thái Git thì icon tệp cùng màu với chữ: A và U xanh lá, M vàng, D đỏ, R xanh ngọc. Tệp không đổi thì icon xám. Tệp xung đột thì icon đỏ như dấu xung đột. Icon và chữ dùng chung một quy tắc màu. Cây Tệp đánh dấu cả ảnh, lockfile và dotfile đã đổi, kèm chấm ở thư mục chứa chúng. Tệp đang xung đột trong cây Tệp có mã xung đột đỏ như ở danh sách Conflict thay cho trạng thái so với gốc, thư mục chứa nó có chấm đỏ.
- **Hình icon tệp:** theo loại tệp như VS Code, từ bộ Seti đóng gói sẵn, luôn một màu. Tệp không nhận ra loại thì dùng hình tờ giấy. Đi theo REQ-052.
- **Tệp:** cây thư mục, chữ cái git ở mép phải, thư mục chứa thay đổi có chấm. Mục không đọc hiện mờ, tooltip nêu lý do; mục không liệt kê được đếm ở nhãn "Không hiện".
- **Tìm mã:** xem [Tìm mã](#tìm-mã).
- **Thay đổi:** nhánh và gốc so sánh, tổng `+x −y`, danh sách tệp. Nhóm "Nhánh" ở trên cùng chỉ hiện sẵn nhánh mới hoặc đã đổi mà cây này đã đi qua theo reflog, tính từ lúc agent bắt đầu. Nhánh mới hoặc đã đổi mà cây chưa đi qua nằm trong mục "Khác", thu gọn và có đếm số. Bấm một nhánh thì mở diff của nhánh đó. Bấm một tệp thì diff cuộn tới tệp đó. "Không hiện" gập được, nêu tên từng tệp kèm lý do.
- Tab Theo phiên và Cả cây khi được chọn cùng màu và nối liền với thanh ngay dưới, như nhóm tab ở giữa.
- **Theo phiên:** trong Thay đổi, xếp ba cấp: phiên, nhánh, tệp. Hàng nhánh có tên, số tệp và tổng `+x −y`, thu mở được; tệp thụt vào dưới nhánh, có đường dọc nối. Biểu tượng nhánh đang đứng màu xanh lá. Cạnh tên phiên là tên thư mục của cây. Nút `+` chọn xem cùng phiên khác. Đi theo REQ-048. Dưới nhánh chỉ có phần đã xác minh của phiên. Trong cây nhiều phiên hoặc khi phiên không được theo dõi, tệp gán theo giờ sửa nằm ở nhóm riêng Theo giờ sửa, có vòng nét đứt và không cộng vào tổng của nhánh. Phiên không được theo dõi có một hàng nêu trạng thái: phiên Claude chưa cài hook có nút Cài hook, cài xong thì đổi thành nút mở phiên mới; agent không báo lần sửa thì ghi rõ. Tệp còn dòng đổi ngoài công cụ sửa có dấu vòng nét đứt, tooltip nêu số dòng. Tệp có phiên khác cùng sửa hiện icon agent kèm số, bấm để chuyển phiên. Nhánh đang đứng ở trên, các nhánh khác phiên đã sửa ở dưới; mỗi tổng chỉ tính nhánh của nó. Nhánh không còn thì ghi "đã xoá". Lần sửa bị sót hiện "Không ghi nhận N lần sửa" dưới danh sách, tooltip nêu tệp và lý do. Số dòng chưa đọc được hiện "—", tooltip nêu lý do. Dotfile, lockfile và tệp build hiện như tệp khác. Tệp giống bí mật và binary có nhãn `secret`, `binary` thay số dòng, tổng của nhánh nêu tên tệp không tính dòng trong tooltip.
- **Hộp Git:** một hộp duy nhất gần kín cửa sổ, không mở tab. Mở bằng nút cạnh hai tab của Thay đổi, `⌃⇧G`, bảng lệnh hoặc bấm một tệp. Người dùng chốt ngày 2026-12-28 và 2026-12-29. Đầu hộp chọn phạm vi từng agent trong cây hoặc Cả cây, tên nhánh, Pull và Push khi lệch với upstream, Lịch sử. Trái là ô commit rồi danh sách tệp, phải là diff Git đủ ngữ cảnh. Phạm vi một agent xếp tệp theo nhánh. Tệp có nhiều tác giả thì mỗi dòng đổi có vạch màu và số phiên, dấu `?` là chưa rõ tác giả; dòng của phiên đang xem nổi rõ, dòng khác mờ đi. Bấm một tác giả ở đầu tệp thì làm nổi dòng của tác giả đó. `F4` hoặc `⌘G` nhảy tới thay đổi sau và sang tệp kế, `⇧` thì lùi; `↑` `↓` trong danh sách đổi tệp; `Esc` hoặc bấm ra ngoài thì đóng. Nút Mở tệp đưa sang tab tệp ở đúng dòng. Rê dòng bấm `+` hoặc nhấn `Enter` để ghi nhận xét, dùng chung với bảng Nhận xét. "Gửi N nhận xét" gồm mọi nhận xét của nhánh đang xem, mở bảng giao việc với phiên đang xem được chọn sẵn; người dùng xem lại rồi mới gửi. Nút dấu ✓ đánh dấu tệp đã xem; phần phiên sửa trong tệp đổi thì dấu tự mất. Nhận xét và dấu đã xem chỉ ở bộ nhớ. Không có diff Git thì hiện các dòng trong nhật ký kèm nguyên nhân. Cửa sổ hẹp thì danh sách nằm trên diff.
- **Thao tác trên tệp:** mỗi tệp trong Theo phiên, Cả cây và hộp Git có cùng menu chuột phải: Open Changes, Open File, Open File (HEAD), Discard Changes, Stage hoặc Unstage Changes, Add to .gitignore, Reveal in Finder, Reveal in Explorer View, Copy Path. Mục không dùng được thì mờ, tooltip nêu lý do. Rê chuột hiện nút mở tệp, bỏ thay đổi và stage. Đầu tệp trong hộp Git cũng có Stage và Discard. Trong Theo phiên của cây nhiều phiên, Stage và Discard chỉ chạm dòng đã xác minh của phiên đó và menu ghi tên phiên; tệp đoán theo giờ sửa thì chạm cả tệp và câu hỏi lại ghi "Bỏ cả tệp". Open File (HEAD) mở tab chỉ đọc có nhãn `HEAD`.
- **Commit:** ô nội dung commit ở trên cùng trong Theo phiên, Cả cây và hộp Git, dùng chung một nội dung cho mỗi cây; nút Commit nằm trọn một hàng, mũi tên bên phải mở Commit (Amend), Commit & Push, Commit & Sync, Commit & tạo PR; mục nào không chạy được thì mờ và nêu lý do. Dưới ô này ở Cả cây là Đã stage, Chưa stage, Nhánh và So với nhánh gốc, mục con thụt vào dưới tên nhóm. Mỗi tệp có nút stage, bỏ stage, bỏ thay đổi khi rê chuột. Trong hộp Git, nút ở đầu tệp làm theo khối đang đứng hoặc các dòng đã chọn, Enter là stage. Ở phạm vi một agent, nút là Commit phần của agent đó: stage các dòng đã xác minh rồi commit luôn. Đã stage sẵn dòng của người khác thì nêu tên tệp và chờ bấm Commit cả. Tệp chưa commit hết được đếm dưới ô commit, phần còn lại vẫn nằm trong cây. Bỏ thay đổi hỏi lại tại chỗ và có nút Hoàn tác.
- **Chữ cho dev:** dùng thuật ngữ Git và dev như trên dòng lệnh: `lockfile`, `secret`, `dotfile`, `stash@{0}`, pop, drop, abort, continue, current, incoming, upstream, detached HEAD. Không dịch hay diễn giải. Tệp bị ẩn diff vẫn có chữ trạng thái Git và số dòng như tệp khác, kèm một nhãn ngắn nêu lý do; tooltip nói rõ. Trong hộp diff, bấm vào tệp thì mở diff luôn; ở chỗ xếp nhiều tệp thì thu gọn, bấm mới tải. Chỉ tệp `secret` không mở được. Secret chưa ignore có dấu đỏ ở cây worktree và một dòng đỏ kèm nút `Add to .gitignore`; `git rm --cached` phải hỏi lại. Khi rê chuột, nút thao tác thay chỗ nhãn và số dòng để tên tệp không bị cụt.
- **Việc xoá, bỏ hoặc huỷ:** mục trong menu và nút xác nhận luôn màu đỏ; nút chỉ có biểu tượng thì xám, đỏ khi rê chuột hoặc chọn bằng bàn phím.
- **Pull request:** mở từ nút ba chấm, mục này ghi rõ repo trên GitHub. Chưa có PR thì trái là các commit, phải là tiêu đề và mô tả soạn sẵn từ commit, nhánh nhận, nút Tạo bản nháp và Tạo PR; nhánh chưa push hết thì chỉ có nút Push. Có PR thì trái là check, hỏng và đang chạy đứng trước; phải là dòng thời gian như GitHub, mỗi loại một hình: mô tả là thẻ đầu nền xanh; bình luận là thẻ có bong bóng; review là mốc có kết quả, con mắt xám khi chỉ nhận xét, ✓ xanh khi duyệt, biểu tượng đỏ khi yêu cầu sửa. Nhận xét trên mã nằm dưới review của nó, có tệp và dòng, đoạn mã, nhận xét gốc, trả lời thụt vào; đã giải quyết thì thu gọn, mã đã đổi thì có nhãn. Tài khoản bot có nhãn `bot` và ảnh đại diện vuông. Biểu tượng và nhãn PR đổi hình và màu theo GitHub: đang mở xanh lá, đã merge tím, đã đóng đỏ, nháp xám. Check gom theo workflow. Mỗi job mở ra chuỗi bước nối bằng đường dọc theo thứ tự chạy, job hỏng hoặc đang chạy mở sẵn, bước đang chạy là chấm vàng, bước chờ là vòng rỗng, và có nút mở trang job trên GitHub. Job đã xong có nút xem log: log hiện ở phần phải thay dòng thời gian, cuộn sẵn tới lỗi cuối cùng, dòng lỗi nền đỏ, tên bước in đậm; check hỏng thì đầu log có nút Giao việc, mở bảng yêu cầu với đoạn log quanh lỗi đó; có nút chép, mở trên GitHub và đóng. Trước chữ Check có vòng xoay khi còn check đang chạy, xong thì là ✓ hoặc ✕. Cạnh trạng thái PR là một ký hiệu check và số đã đạt trên tổng như GitHub, ví dụ chấm vàng `2/3`. Yêu cầu sửa, xung đột và commit khác bản tại máy là nhãn ngắn trên cùng dòng, không viết thành câu. Merge hỏi lại tại chỗ, tooltip của nút nêu đủ lý do.
- **PR và CI cạnh nhánh:** nhánh có PR thì dưới hàng tên nhánh có một dòng: biểu tượng PR, số, ký hiệu check kèm số đã đạt, tiêu đề. Bấm để mở hộp Pull request. Trong Lịch sử, commit đã push có ✓, ✕ hoặc chấm vàng ở cuối hàng. Không đọc được thì hiện "—", tooltip nêu nguyên nhân. Desk tự đọc theo [ADR-0027](../decisions/ADR-0027-watch-pull-requests.md).
- **Blame:** nút trên thanh của tab tệp hiện cột tác giả và thời điểm, ghi một lần cho mỗi đoạn liền nhau. Rê chuột thấy tiêu đề và mã commit, bấm thì mở hộp lịch sử.
- **Ảnh và submodule:** ảnh đổi hiện bản trước và bản sau trên nền ô cờ, kèm kích thước và cỡ tệp, xếp dọc hoặc hai bên theo chế độ xem. Bản không có tệp ghi "Không có tệp". Submodule hiện commit cũ và mới, stage trọn, không có nút bỏ thay đổi.
- **Soạn nội dung commit:** nút ở góc ô nội dung khi ô còn trống và đã stage. Đang soạn thì nút thành Dừng. Model chưa đọc hết tệp nào thì ghi số tệp ngay dưới ô, rê chuột thấy tên.
- **Mã quanh khối:** dòng `@@` có nút mở thêm 20 dòng phía dưới khối trước hoặc phía trên khối này; còn ít hơn thì một nút mở hết. Cuối tệp cũng có nút mở. Các khối chạm nhau thì gộp lại.
- **Outgoing:** dưới ô commit, liệt kê commit sắp push, mới nhất trước: mã ngắn, tiêu đề, agent; chưa rõ agent thì `?`. Số trên nút Push là số commit này. Push xong mà agent đã commit thêm thì commit đó hiện ở đây. Không có gì để push thì ẩn cả mục.
- **Nhánh và remote:** bấm tên nhánh cạnh nút Commit để tìm, đổi hoặc gõ tên nhánh mới. Nút ba chấm có Fetch, Pull, Push kèm nơi nhận, rồi Merge, Rebase, Stash, Xoá nhánh. Danh sách nhánh đọc lại khi mở và nêu mã commit ngắn; merge, rebase lấy đúng commit đó, còn commit mới hơn thì nêu số. Xoá nhánh hoặc stash xong có nút Hoàn tác. Có agent đang chạy trong cây thì hiện tên agent và nút Vẫn làm. Khi merge, rebase, cherry-pick hoặc revert dở có thanh Abort, Skip và Continue; merge không có Skip. Không còn gì để commit thì Continue khoá kèm lý do và Skip chạy ngay.
- **Conflict:** đang có conflict thì hộp Git mở thẳng phạm vi Conflict, hộp đang mở mà vừa có conflict thì tự chuyển sang; bấm tệp conflict ở bảng cũng tới đây. Đầu hộp ghi thao tác, nhánh nguồn → nhánh nhận và số tệp đã resolve. Danh sách có mã trạng thái của Git và agent của hai bên, tệp đã resolve xếp nhóm riêng. Mỗi khối có Current và Incoming cạnh nhau, ghi nhánh, hash, agent; dưới là Result sửa trực tiếp được. Current luôn xanh, Incoming luôn cam, từ nút Accept, dòng đổi tới Result; Accept Both mang cả hai màu. Nút chưa chọn nền nhạt có chấm màu, nút đã chọn tô đặc có dấu ✓, dòng của bên không chọn mờ đi; phần tự gõ trong Result nền trung tính, phần chưa chọn gạch chéo. Đánh dấu resolved chỉ bật khi mọi khối đã chọn. Bên đã xoá tệp thì ghi Đã xoá tệp, bên kia hiện phần đã đổi. Giao cho agent mở bản yêu cầu soạn sẵn.
- **Lịch sử commit:** mở từ nút ba chấm, cùng khung với hộp diff. Trái là danh sách commit có sơ đồ nhánh, tên nhánh và tag; phải là diff của commit so với cha thứ nhất, mỗi tệp gập được. Nút Nhánh này, Mọi nhánh đổi phạm vi; icon đồng hồ ở đầu tệp thì lọc lịch sử theo tệp đó. Ô lọc tệp và nút bỏ qua khoảng trắng nằm trên diff. Cherry-pick và Revert hỏi lại tại chỗ. Commit có dòng của agent nào thì cuối hàng và đầu commit hiện logo kèm mã phiên.
- **Nhận xét:** trên cùng là phần nghiệm thu gồm nút chọn Chưa rõ, Đạt, Không đạt, ô ghi lệnh và kết quả, công tắc Đã duyệt diff; chỉ bật khi đang xem diff so với nhánh gốc. Dưới là nhận xét theo tệp, nút Chép yêu cầu và nút Xem trước và gửi, mở bảng Giao việc.

#### Giao việc

Đi theo REQ-047.

- Mở từ icon ở đầu tab agent, tab tệp, terminal, từ một dòng kết quả tìm hoặc bảng lệnh. Chưa chọn dòng nào thì cạnh icon hiện "Chưa chọn dòng".
- Đầu bảng có tên nhánh hoặc thư mục, tooltip ghi đường dẫn đầy đủ.
- Agent nhận là các nút chọn một như ở bảng tạo phiên: logo hãng, tên, ký hiệu nơi chạy; trùng tên thì thêm mã phiên. Có một agent thì chọn sẵn, nhiều agent thì phải chọn. Không có agent nào thì ghi "Chưa có agent đang chạy" và chỉ còn nút Chép yêu cầu.
- Mỗi ngữ cảnh là một chip ghi nguồn và phạm vi dòng, có nút ✕ để bỏ. Ô "Nội dung sẽ gửi" hiện toàn bộ; số ký tự ở góc chuyển đỏ khi vượt giới hạn và nút Gửi tắt.
- Trạng thái gửi nằm trên nút: "Đang gửi…", "Đã gửi". Gửi lỗi thì nêu nguyên nhân, không tự gửi lại.

Bản thử `agent-workbench-2026-12-27-r1` bổ sung hai vùng soạn/ngữ cảnh và bản xem trước, thu về một cột dưới 761 px; Ctrl/Cmd+Enter gửi chủ động và chặn IME hoặc giữ phím. Bảng tạo phiên có đầu bảng, nút đóng, cuộn trong cửa sổ thấp và trả focus khi đóng. Nguồn tham khảo, ảnh theo bước, phép đo và trạng thái chờ người dùng nghiệm thu nằm trong [bản nghiệm thu tạo phiên và giao việc](agent-workbench-acceptance.md). Phần thử này chưa thay cho xác nhận giao diện đã duyệt ở trên.

#### Thao tác

| Thao tác | Chuột | Bàn phím |
|---|---|---|
| Đổi màn Workspace, Tổng quan | Thanh icon trái | `⌘1`, `⌘2` |
| Mở Cài đặt | Bánh răng ở đáy thanh icon trái | `⌘,` |
| Đi tới tab, worktree, repo, tệp | Bấm ô Đi tới | `⌘P` |
| Tìm chức năng | Bấm ô Đi tới rồi gõ `>` | `⌘K` |
| Mở thư mục | Bảng Đi tới, nút ở tab chào | `⌘O` |
| Phiên agent mới | Nút `+` ở worktree | `⌘N` |
| Mở khung Tệp, Tìm mã, Thay đổi, Nhận xét | Thanh icon phải | `⇧⌘E`, `⇧⌘F`, `⇧⌘R`, `⇧⌘M` |
| Mở khung Hỏi mã | Thanh icon phải | `⌃⌘I` |
| Gập thanh bên, khung bên phải | Nút gập, hoặc kéo thật hẹp | `⌘B`, `⌥⌘B` |
| Chia nhóm tab sang phải, xuống dưới | Nút ở góc nhóm | `⌘\`, `⇧⌘\` |
| Đóng tab | Nút đóng trên tab | `⌘W` |
| Chỗ khớp hoặc thay đổi sau, trước | Nút lên, xuống ở đầu tab | `⌘G`, `⇧⌘G`, hoặc `F4`, `⇧F4` |
| Đổi cỡ một vùng | Kéo vạch, bấm đúp để về mặc định | Mũi tên khi đang chọn vạch |

### Hỏi mã

Duyệt ngày 2026-12-26; đi theo REQ-015. Khung bên phải, cạnh Tìm mã, để câu trả lời còn trên màn hình khi mở tệp từ dẫn chứng.

- Mỗi câu hỏi độc lập, model không nhớ câu trước. Mỗi lúc chạy một câu; nút gửi đổi thành nút Dừng. Dừng thì ngắt luôn kết nối tới model.
- Đang chạy thì các bước nối nhau bằng một đường. Bước xong thành dấu ✓, đường chạy xuống rồi hàng kế mới hiện. Bước xong có thời gian riêng. Tên tệp rút gọn, tooltip có đường dẫn đủ. Vòng xoay chỉ ở bước đang chạy.
- Mỗi ý có dẫn chứng ngay dưới; bấm thì mở tệp đúng dòng ở vùng giữa. Phần còn thiếu và trần đã chạm hiện ngay sau các ý. Ý bị loại nằm trong nhóm gập kèm lý do.
- Các bước đã làm, số đoạn đã đọc, phần bị bỏ và tên model nằm trong nhóm gập cuối câu. Repo có luật dự án thì nhóm này ghi "Chưa kèm luật dự án", vì Desk chưa chạy harness.
- Thiếu bằng chứng và Đã dừng dùng gạch ngang, không phải lỗi. Lỗi nêu nguyên nhân, có Hỏi lại và Cài đặt model.
- Thông báo nổi nằm trên ô nhập để không che nút Dừng.

### Trang quản lý

- Đầu trang là `PageHeader`: đường dẫn nằm trên, chữ 13 px, các cấp cha ngăn bằng `/` nhạt, cấp cuối đậm; cấp nào bấm được thì đưa về màn đó. Tiêu đề bên dưới là tên trang, chữ 30 px đậm, 24 px ở vùng hẹp. Việc chính của trang nằm ở mép phải.
- Trang thuộc repo đi từ "Workspace / tên repo". Cài đặt chung của máy chỉ có tiêu đề, không có đường dẫn; module Worktree liệt kê cấu hình riêng của từng repo.
- Trang quản lý không có thanh bên, khung dưới hay khung bên phải của Workspace. Thanh icon trái và thanh trạng thái vẫn ở nguyên chỗ.

#### Thống kê agent trong Tổng quan

Người dùng chọn ngày 2026-12-25 sau khi xem ba phương án. Đi theo REQ-042.

- Một hàng lọc ở trên cùng áp dụng cho cả trang: khoảng thời gian, cách đếm token, nút Nguồn và Đọc lại. Mặc định là Hôm nay và Token mới, không gồm đọc cache.
- Khối đầu có số lớn, mức đổi so với cùng khoảng trước, ba số phụ và biểu đồ. Mức đổi dùng mũi tên, không tô xanh đỏ vì dùng nhiều hay ít không phải tốt hay xấu.
- Biểu đồ có ba kiểu: chấm, cột khối và đường; mở sẵn cột khối. Hôm nay có vạch giờ hiện tại, các giờ chưa tới hiện số hôm qua bằng hình rỗng. Rê chuột hoặc dùng `←` `→` thì xem từng cột.
- Các phần của một tổng dùng một màu xanh với độ đậm khác nhau, tối đa bốn phần, phần thừa gộp vào "Khác" kèm số lượng.
- Dưới biểu đồ là Worktree, Hạn mức rồi Phiên. Dải ô ở mỗi worktree cho biết giờ hoặc ngày nào dùng nhiều. Phiên ngoài worktree đang mở hiện tên thư mục, dòng dưới ghi "Chưa gán". Worktree và Phiên hiện 8 dòng dùng nhiều nhất, nút "Còn N" mở hết.
- Thước hạn mức dùng màu nút chính. Ảnh chụp cũ hơn 10 phút thì thước chuyển xám và ghi "Đã cũ"; qua giờ đặt lại thì bỏ số.
- Chưa bật nguồn nào thì trang hiện bảng Nguồn nhật ký, dấu ba thanh và nút Tìm mã.
- Đổi khoảng hoặc cách đếm thì chữ số lăn và cột mọc lên một lần; bật giảm chuyển động thì đổi ngay.

### Đi tới

Duyệt ngày 2026-12-25; đi theo REQ-030. Một bảng, hai phím: `⌘P` để đi tới, `⌘K` để tìm chức năng. Gõ `>` ở đầu cũng chuyển sang tìm chức năng, `⇧⌘P` như `⌘K`.

- Ô "Đi tới" ở thanh bên giãn ra thành bảng ngay tại chỗ, giữ góc trên bên trái. Thanh bên đang gập thì ô thu thành nút kính lúp, vẫn lõm như ô, và bảng giãn ra từ chính nút đó.
- Chưa gõ thì hiện tab đang mở, agent đang chờ đứng đầu, rồi worktree. Tab đang xem không hiện.
- Gõ thì chia nhóm Tab đang mở, Worktree, Repo, Tệp; nhóm có dòng khớp tốt nhất đứng trước. Trong nhóm, khớp đúng tên đứng trước, rồi đầu tên, trong tên, trong đường dẫn. Gõ không dấu vẫn khớp, nhiều từ thì phải khớp đủ.
- Mỗi nhóm hiện 6 dòng, dòng "Còn N" mở hết. Nhóm Tệp hiện 50 dòng tốt nhất, tiêu đề ghi số đang hiện trên tổng.
- `tên:42` mở tại dòng 42, kể cả khi tệp đã có tab. Dòng vượt cuối tệp thì tới dòng cuối; dòng bị che thì tới khối che.
- Tệp lấy từ worktree đang chọn. `Tab` hoặc cụm chuyển ở đáy đổi sang mọi worktree; mở lại bảng thì về worktree đang chọn.
- Tệp đã có tab chỉ hiện ở nhóm Tab đang mở. Repo và worktree không mở được vẫn hiện, mờ và kèm lý do.
- Nhãn "Không hiện N" có tooltip đếm theo từng lý do và nói rõ mỗi thư mục tính là một mục, chưa đếm tệp bên trong. Danh sách tệp dừng ở 20.000 tệp mỗi worktree; phần vượt có nhãn "Đã cắt N".
- Đang đọc hoặc lỗi khi đọc tệp thì tab, worktree và repo vẫn dùng được; lỗi nằm trong bảng kèm nguyên nhân.
- Mỗi dòng có icon, tên, rồi thư mục hoặc nhóm bằng chữ nhạt trên cùng hàng. Icon dùng màu chữ, không tô màu theo nhóm.
- Dòng đang chọn nổi lên. `↑ ↓` đổi dòng, đi hết thì quay vòng; `Enter` mở hoặc chạy. Không có dòng nào khớp thì bảng nói rõ chữ đã gõ.
- `Esc` thì con trỏ về chỗ đang đứng trước đó. Đi tới một tab thì con trỏ vào tab đó.

### Tìm mã

Đi theo REQ-025, REQ-026 và REQ-027. Khung Tìm mã nằm bên phải, tệp mở ở vùng giữa.

- Ô tìm có ba nút `Aa`, `ab`, `.*`. Dưới đó là ô phạm vi, tổng số chỗ khớp và số tệp, rồi danh sách theo tệp. Tổng chưa đếm hết thì có dấu `+` đứng sau.
- `Enter` hoặc `⌘G` mở chỗ khớp kế tiếp. Tab tệp hiện cả tệp, đánh dấu mọi chỗ khớp; chỗ đang đứng có nền xanh đặc, các chỗ còn lại có viền.
- Đi hết chỗ khớp của một tệp thì sang tệp kế.
- Phạm vi chọn trong các worktree của thư mục đang mở và của thư mục worktree đã chọn trong Cài đặt. Bảng chọn có ô lọc, nhóm theo thư mục hoặc theo repo, dấu chọn một phần, nhánh và số chỗ khớp. Repo không đọc được vẫn có tên kèm lý do, không chọn được.
- `Enter` chọn hoặc bỏ dòng đang đứng, `⌥Enter` chọn riêng dòng đó, `←` `→` gập mở nhóm. Đổi phạm vi là tìm lại ngay.
- Phạm vi có hơn một worktree thì kết quả nhóm theo worktree; băng tên dính ở đầu danh sách, có nhánh và số chỗ khớp.
- Chưa chọn worktree nào thì có nút chọn tất cả.

### Diff

Đi theo REQ-033. Tab diff gộp mọi thay đổi của một worktree so với gốc.

- Đầu tab có cụm chọn "Từ lúc bắt đầu", "So với nhánh gốc", "Chưa commit". Mặc định là so với nhánh gốc. Cây chưa có điểm xuất phát thì không có "Từ lúc bắt đầu"; diff của một nhánh không có "Chưa commit".
- Điểm xuất phát không còn là tổ tiên của HEAD thì có nhãn "Từ merge-base" kèm chấm cam.
- Nhận xét theo từng chế độ. Chế độ khác đang có nhận xét thì nhãn của nó kèm số.
- Vùng hẹp thì cụm chọn xuống hàng riêng.
- Mọi tệp nằm trong một cuộn. Đầu tệp dính ở trên khi cuộn, gập được, có chữ cái git, đường dẫn, `+x −y` và nút mở tệp.
- Mặc định là inline, một cột. Một nút đổi sang side-by-side, hai bên; lựa chọn được nhớ.
- Dòng thêm dùng nền `diff-added`, dòng xoá dùng nền `diff-removed`. Phần chữ đổi trong dòng có nền đậm hơn. Dấu `+`, `-` luôn có, nên không chỉ dựa vào màu.
- Đầu tab có vị trí như `1/4` và nút đi qua từng cụm thay đổi, đi hết tệp thì sang tệp kế.
- Rê vào dòng thì có nút `+` ở lề để nhận xét; bằng phím thì `↑ ↓` chọn dòng, giữ `⇧` để chọn nhiều dòng, `Enter` để viết, `⌘↩` để lưu. Nhận xét nằm ngay dưới dòng.
- Dòng bị che là khối lõm có vân chéo.

### Terminal

Đi theo REQ-031. Khung dưới hiện terminal của worktree đang chọn; đổi worktree thì đổi theo, terminal của cây kia vẫn chạy.

- Mỗi tab mang tên tiến trình đang chạy ở tiền cảnh, như `zsh`, `npm`, `cargo`. Trùng tên thì tab sau thêm số thứ tự. Tab có nhiều ô thì kèm số ô và lấy tên theo ô đang chọn.
- Nút `+` mở terminal ngay trong worktree đang chọn, không hỏi thư mục.
- Terminal chuyển được giữa khung dưới và vùng giữa mà tiến trình không dừng.
- Mỗi agent của worktree có một tab đầu ra trong khung dưới, chỉ đọc, có icon agent.
- Thanh công cụ có đưa lên giữa, chia ngang, chia dọc, phóng to và gập. Phóng to thì khung chiếm cả vùng giữa.
- Ô không có thanh tên. Ô đang chọn có viền màu nhấn; tab chỉ có một ô thì không cần viền.
- Tiến trình thoát thì terminal in một dòng màu chữ phụ kèm mã thoát hoặc tín hiệu, tab có icon đạt hoặc không đạt. Bấm phím bất kỳ trong ô để mở lại ở đúng thư mục cũ; phím giữ, phím tắt và phím cuộn không tính.
- Không mở được terminal thì lỗi và nguyên nhân in màu đỏ ngay trong ô.
- Đầu ra bị bỏ hiện thành nhãn trên thanh công cụ, như `−4 MB`. Bấm vào thì thấy số byte bỏ vì hiện không kịp và giới hạn cuộn 5.000 dòng.
- Mở lại Desk thì tab được dựng lại bằng shell mới; đầu ra cũ không được lưu.

| Thao tác | Bàn phím | Tác dụng ở |
|---|---|---|
| Hiện hoặc gập khung dưới | ``⌃` `` | Mọi nơi |
| Terminal mới | ``⌃⇧` `` | Mọi nơi |
| Terminal mới | `⌘T` | Khung dưới |
| Chia ngang, chia dọc | `⌘D`, `⇧⌘D` | Trong terminal |
| Đóng ô | `⌘W` | Trong terminal |
| Đóng tab | `⇧⌘W` | Khung dưới |
| Phóng to, thu về | `⇧⌘↩` | Khung dưới |

### Thanh trạng thái

Các mục dưới đây tạm chốt ngày 2026-12-24. Mỗi mục có icon, nhãn và giá trị; bấm vào thì mở bảng chi tiết ngay phía trên, kèm nút tới đúng module cài đặt.

| Mục | Giá trị | Ẩn được |
|---|---|---|
| Model | Sẵn sàng, đang nạp, không kết nối được, lỗi | Không |
| Bỏ qua | Số tệp và thư mục không đọc; bảng ghi từng lý do và số dòng bị che | Không |
| Chia sẻ | Mức quyền MCP của repo đang mở | Không |
| Harness | Phiên bản, hoặc đang tắt | Có |
| Dải đo | CPU, RAM, Swap, GPU, Ổ đĩa, Mạng, mỗi chỉ số có biểu đồ một phút chạy liên tục | Có |

- Model không trả lời thì nói rõ địa chỉ đã gọi, việc nên làm và phần nào vẫn dùng được.
- Đáy thanh bên và đáy các khung thẳng hàng. Khung trong Workspace chỉ có viền mảnh, không đổ bóng xuống thanh trạng thái.
- Thanh cao 24 px, bằng vùng bấm nhỏ nhất, để dành chỗ cho phần đọc mã.
- `Esc` hoặc bấm ra ngoài thì đóng bảng.

### Dải đo

Đi theo REQ-034, chỉ có trên macOS; người dùng yêu cầu ngày 2026-12-26 theo ý tưởng của ứng dụng Stats.

- Mỗi chỉ số ở thanh trạng thái có nhãn, biểu đồ nhỏ và số đang đo. RAM căng thì biểu đồ của RAM và Swap đổi sang cam, nguy cấp thì đỏ. Không đọc được thì hiện dấu gạch, không hiện 0.
- Mỗi chỉ số có một thẻ riêng, mở ngay trên chỗ vừa bấm và chỉ nói về chỉ số đó; người dùng chốt ngày 2026-12-26. Không có hàng chuyển sang chỉ số khác trong thẻ. Đầu thẻ là tên và cụm chọn 2 phút, 15 phút, 1 giờ, 24 giờ; chiều cao theo nội dung.
- Biểu đồ trôi đều sang trái theo thời gian thật, thang cố định 0–100% cho CPU và GPU. Chỗ không có mẫu, như lúc máy ngủ, thì để đứt. Khoảng dài ghi "Trung bình 10 giây", "30 giây" hoặc "5 phút".
- Số lớn lăn khi đổi, thanh nhân CPU chạy tới mức mới, hàng ứng dụng trượt khi đổi hạng. Chọn giảm chuyển động thì tất cả đứng yên.
- Cửa sổ hẹp hơn 1460 px thì ẩn biểu đồ nhỏ của Ổ đĩa và Mạng, hẹp hơn 1280 px thì ẩn mọi biểu đồ nhỏ, hẹp hơn 1180 px thì các mục bên trái chỉ còn icon và giá trị. Sáu chỉ số luôn bấm được.
- Khi thẻ mở, thông báo nổi dời lên góc trên để không che số.

### Bảng tài nguyên

Duyệt ngày 2026-12-24; đi theo REQ-034, chỉ có trên macOS. Bảng ở thanh menu có CPU, RAM, SSD và Mạng; người dùng yêu cầu thêm SSD và đủ số liệu như Stats ngày 2027-01-01.

- CPU, RAM, SSD và mạng là bốn mục riêng trên thanh menu: mục đang mở có nền sáng riêng, bảng hiện ngay dưới nó và kéo được bằng `⌘`. Mỗi mục có hai dòng: nhãn nhỏ trên, số đậm dưới; mạng ghi tải lên trên, tải xuống dưới. Chữ một màu theo thanh menu; RAM căng thì có thêm tam giác cạnh nhãn.
- Bấm chỉ số nào thì bảng mở đúng mục đó, ngay dưới thanh menu. Bấm lại, bấm ra ngoài hoặc `Esc` thì đóng. Bấm chuột phải có "Mở FLOW" và "Thoát FLOW".
- Bảng rộng 356 và cao theo nội dung, không vượt mép dưới màn hình. Danh sách ứng dụng cao cố định và cuộn riêng; ở SSD và Mạng thì thấp hơn vì thường ít ứng dụng. Trên cùng là tên chỉ số; muốn xem chỉ số khác thì bấm mục của nó trên thanh menu.
- Mỗi mục đi từ số lớn, biểu đồ hai phút gần nhất, phần cấu tạo, tới danh sách ứng dụng. Rê chuột trên biểu đồ thì các số phía trên và phần cấu tạo đổi theo lúc đó; danh sách ứng dụng luôn là hiện tại.
- Mỗi loại nhân có màu riêng theo năng lực: ngọc cho Tiết kiệm, tím cho Hiệu năng, hồng đậm cho Siêu. Ba màu này chỉ dùng cho nhân CPU, luôn kèm nhãn.
- Người dùng / Hệ thống của CPU dùng một màu xanh với hai độ đậm. Ứng dụng, Hệ thống giữ, Đã nén của RAM là xanh dương, ngọc, tím; tải lên và tải xuống, đọc và ghi là xanh dương và ngọc; luôn có nhãn. Hai chiều mỗi bên một thang, mức cao nhất ghi ở đúng bên đó; người dùng chốt ngày 2027-01-01 để bên nhỏ không thành đường phẳng khi bên kia tăng vọt. Hai bên không so được bằng độ cao.
- Mức cao nhất của biểu đồ nằm ngoài vùng vẽ để không đè lên đỉnh.
- Khi bảng mở, số lớn đổi mỗi giây và đổi ngay, không có hiệu ứng lật; biểu đồ vẫn hai giây một điểm. Số nào không đọc được thì hiện dấu gạch.
- Mỗi số đo đứng một ô riêng có nhãn ở trên. Không nối nhiều số bằng dấu chấm và không đặt chữ sát số trong cùng một giá trị; người dùng chốt ngày 2027-01-01. Tải hệ thống là ba ô 1, 5, 15 phút kèm số nhân của máy.
- Số nào nói được tình trạng máy thì tô theo mức: xanh lá là bình thường, cam là cao, đỏ là nguy hiểm. Cam và đỏ luôn kèm tam giác và chữ cho trình đọc màn hình. Số không có mức nguy cơ, như dung lượng tổng, tốc độ, thời gian bật máy, giữ màu chữ thường. Không đọc được thì không tô. Ngưỡng nằm ở `ui/src/resourceLevels.ts`:

  | Số đo | Cao | Nguy hiểm |
  |---|---|---|
  | CPU, từng cụm nhân, GPU | 60% | 85% |
  | Tải hệ thống trên mỗi nhân | 1 | 2 |
  | Nhiệt độ CPU | 80 °C | 95 °C |
  | RAM và áp lực | macOS báo căng | macOS báo nguy cấp |
  | Swap so với RAM | 25% | 50% |
  | SSD đã dùng | 80% | 90% |
  | Nhiệt độ SSD | 60 °C | 70 °C |
  | Tình trạng SSD | còn 20% | còn 10% hoặc ổ báo lỗi |
  | Độ trễ | 100 ms | 300 ms |
  | Độ biến thiên | 30 ms | 100 ms |
  | Kết nối | | mất kết nối |

- Ba cụm nhân nằm gọn trong lề bảng.
- Đầu bảng RAM chỉ có số đang dùng trên tổng và phần trăm; áp lực, mức áp lực và Swap là ba ô dưới phần cấu tạo. RAM đầy mà macOS báo bình thường thì không tô cảnh báo, vì macOS dùng RAM trống làm bộ đệm.
- Khi thanh menu hết chỗ, macOS không xếp thêm mục mới, kể cả trong phần "»"; mục của FLOW có thể không hiện cho tới khi bớt mục khác.
- SSD ghi phần trăm đã dùng, tên trên thanh menu và tên bảng đều là SSD. Bảng SSD có tổng đã đọc và ghi từ lúc bật máy, nhiệt độ và tình trạng. Bảng Mạng ghi mỗi thông tin kết nối một hàng, chữ chọn được để chép. macOS che địa chỉ MAC đang dùng với ứng dụng thì hiện địa chỉ gốc của máy dưới nhãn "MAC gốc của máy", kèm lý do khi rê chuột; không có địa chỉ gốc thì hiện dấu gạch. Không hiện địa chỉ giả. Internet, độ trễ, độ biến thiên và 90 ô lịch sử chỉ có khi bật đo kết nối; chưa bật thì ghi "Chưa đo".
- Tiến trình gộp theo ứng dụng, dải nền sau tên cho biết tỉ lệ so với ứng dụng đứng đầu. Bấm để xem tiến trình con. Danh sách bị cắt thì ghi số đang hiện trên tổng số.

### Cài đặt

Đi theo REQ-028, lưu theo REQ-029; tạm chốt ngày 2026-12-24. Workspace không đặt nút đổi nền hay kiểu hiển thị ở đầu trang, tất cả nằm ở đây.

| Nhóm | Module |
|---|---|
| Cá nhân | Giao diện, Bố cục, Phím tắt |
| Chức năng | Tìm mã, Ngữ cảnh |
| Kết nối | Model, FLOW Harness, Agent, Worktree, MCP, Chia sẻ qua MCP |
| Hệ thống | An toàn, Dữ liệu cài đặt |

- Danh sách module và ô tìm cài đặt ở bên trái, nội dung một module ở bên phải. Ô tìm lọc trên mọi module, gõ không dấu vẫn khớp. Bảng Đi tới mở thẳng được từng module bằng `⌘K`.
- Nội dung giãn hết chiều ngang còn lại. Mỗi hàng có icon nói đúng việc, tên, mô tả và điều khiển sát mép phải. Ô icon phẳng vì không bấm được.
- Lựa chọn trong cụm chuyển cũng có icon. Cài đặt dùng bánh răng.
- Desk mặc định tiếng Anh. Ngôn ngữ là mục đầu của module Giao diện, gồm English và Tiếng Việt, mỗi ngôn ngữ ghi bằng tên của chính nó. Đổi thì mọi màn, hộp thoại và menu đổi ngay, tab và terminal giữ nguyên. Số, ngày và giờ viết theo ngôn ngữ đang chọn. Ô tìm cài đặt khớp chữ của cả hai ngôn ngữ.
- Thuật ngữ Git, tên sản phẩm, nội dung repo, đầu ra của model và lỗi của lõi giữ nguyên ở cả hai ngôn ngữ. Nhãn trong tài liệu này ghi theo bản tiếng Việt.
- Không lấy được `PATH` của shell đăng nhập thì hàng "PATH" đứng trên các agent, nêu lý do và nói đang dùng `PATH` hiện có. Bảng tạo phiên agent cũng báo. Agent mặc định không tìm thấy vẫn có tên ở cả hai nơi, ghi "Không tìm thấy chương trình trong PATH" và không bật được.
- Module Agent làm theo Orca, người dùng chốt ngày 2026-12-25. Hàng đầu là "Quyền của mọi agent". Mỗi agent một dòng: logo hãng, tên, ký hiệu nơi chạy, dòng lệnh sẽ chạy bằng font mono, công tắc và nút mở rộng. Cuối trang là thư mục worktree.
- Module Worktree có một nhóm cho mỗi repo. Cấu hình cá nhân ghi ở tệp cài đặt Desk và thắng `flow.worktree.toml` tại gốc repo. Lệnh từ repo cần duyệt; đổi setup hoặc archive thì duyệt lại. Bảng cho xem setup, archive, tệp chép, thư mục dùng chung và chế độ khởi động agent. Ở bảng tạo agent, công tắc setup bị khoá khi lệnh repo chưa duyệt. Tab agent có chip Setup và Archive kèm trạng thái; bấm chip thì mở tab terminal của lệnh đó, có mã thoát và nút Dừng. Trong lúc chờ setup, tab agent hiện luôn đầu ra setup. Archive lỗi thì hỏi Giữ lại hay Xoá tiếp.
- Mở dòng agent ra có Lệnh, Model, Effort, Quyền, Tham số và Môi trường. Agent chưa có adapter chỉ có Lệnh, Tham số và Môi trường; opencode không có Effort và ghi rõ model chạy tại máy; agy không có Effort vì mức suy luận nằm trong tên model. Tham số là các chip, xoá được từng chip; cờ do Model, Effort và Quyền sinh ra cũng là chip, xoá thì mục đó về mặc định; chip của quyền Hỏi từng lần không có nút xoá vì đã là mặc định. Môi trường thêm bằng `KEY=VALUE`, lưu rồi chỉ hiện tên. Lệnh, Tham số và Môi trường có nút đặt lại.
- Quyền có ba mức: Hỏi từng lần là mặc định, Tự duyệt an toàn, Toàn quyền. Từng agent chọn được "Như mọi agent". Toàn quyền dùng màu cảnh báo ở menu, ở chip và cạnh tên agent. Tham số đã có cờ quyền, model hay effort thì mục đó khoá lại và ghi "Quyền đã đặt trong Tham số".
- Đổi cách chạy agent phải qua hộp xác nhận của hệ điều hành gắn vào cửa sổ, nút "Lưu" và "Huỷ". Huỷ thì trang giữ giá trị cũ và ghi "Chưa lưu" kèm lý do. Bật tắt agent không hỏi.
- Module MCP có hai nhóm: Server dùng chung và "Trong agent của bạn". Trạng thái là dấu, lý do và lần kiểm nằm trong tooltip; chạy được thì không hiện dấu. "Đăng nhập" bị khoá, tooltip ghi "Chưa hỗ trợ đăng nhập". Thêm server hỏi xác nhận như cách chạy agent.
- Đổi là có hiệu lực ngay, không có nút lưu, trừ cách chạy agent ở trên. Mục khác mặc định có nút đưa về mặc định; danh sách module ghi số mục đã đổi.
- Chỉ lưu mục khác mặc định. Giá trị không dùng được thì lấy mặc định, vẫn giữ giá trị cũ và nêu tên ở Dữ liệu cài đặt.
- Địa chỉ model ngoài máy bị từ chối ngay tại ô nhập, kèm lý do.
- Nâng quyền chia sẻ của một repo phải xác nhận sau khi xem phần được chia sẻ và phần giữ lại. Hạ quyền thì có hiệu lực ngay.
- Lớp bảo vệ không tắt được hiện là "Luôn bật", không hiện như một công tắc mờ.
- Công tắc bật dùng màu nút chính, không dùng xanh minh chứng hay xanh đạt.
- Bản phát hành chỉ hiện module đã có chức năng thật phía sau.

## Trang giới thiệu

Thứ tự: ba thanh dấu ấn xuất hiện một mình khoảng 1,5 giây, rồi tiêu đề, cửa sổ sản phẩm dùng thử được, ngữ cảnh, số đo, lệnh cài và chân trang.

- Số đo lấy từ [lộ trình](roadmap.md), kể cả số chưa đạt, kèm ngày và điều kiện đo.
- Chỉ nói những gì bản phát hành làm được.
- Nội dung không phụ thuộc vị trí cuộn: dừng ở đâu cũng đọc được trọn vẹn.

## Giá trị dùng chung

| Vai trò | Nền sáng | Nền tối |
|---|---|---|
| Nền trang | `#edf0f2` xuống `#dfe4e8` | `#1b1d21` xuống `#0b0c0e` |
| Bề mặt | `#ffffff` xuống `#f7f8f9` | `#24272c` xuống `#1a1c20` |
| Phần lõm | `#e6eaed` | `#101215` |
| Chữ chính | `#0e1013` | `#f1f2f4` |
| Chữ phụ | `#555c66` | `#a6abb5` |
| Nút nguy hiểm | Chữ `#a3152a` trên nền hồng nhạt | Chữ `#ff9ba9` trên nền đỏ sẫm |
| Nút chính | Chữ `#ffffff` trên `#3a3e45` xuống `#17191d` | Chữ `#0e1013` trên `#ffffff` xuống `#d3d7dc` |
| Minh chứng | `#2f4bff` trên `#e2e8ff` | `#a9baff` trên `#232f63` |
| Minh chứng đang chọn | `#ffffff` trên `#2f4bff` | `#0e1013` trên `#4c70ff` |
| Việc cần quyết | `#0e1013` trên `#ff6a3d` | Như nền sáng |
| Đạt | `#11663a`, nền `#dcf3e5` | `#86dfa7`, nền `#173824` |
| Không đạt | `#a3152a`, nền `#fce1e5` | `#ff9ba9`, nền `#451923` |
| `diff-added` | Nền `#e7f7ed`, chữ đổi `#a9e5bd`, dấu `#17713f` | Nền `#14291d`, chữ đổi `#23603a`, dấu `#7fd6a0` |
| `diff-removed` | Nền `#fdebed`, chữ đổi `#f7bcc5`, dấu `#b01e35` | Nền `#331a20`, chữ đổi `#7b2c3a`, dấu `#ff9dab` |
| Tệp đã sửa, đã đổi tên | `#7a5700`, `#0b6870` | `#e2c08d`, `#74cdd4` |
| Dấu ấn | `#3f5cff` và `#ff6a3d` | Như nền sáng |

"Xuống" là chuyển sắc từ trên xuống dưới. Cam chỉ dùng cho dấu ấn, dấu báo việc cần quyết và dấu báo agent đổi nhánh. Màu diff chỉ dùng cho diff và trạng thái git, không dùng cho đạt hay không đạt.

Trạng thái luôn có hình riêng, không chỉ dựa vào màu:

| Trạng thái | Cách hiện |
|---|---|
| Đạt, xong | Icon tròn nổi có dấu tick xanh lá. Chữ hiện khi rê chuột và luôn có cho trình đọc màn hình |
| Không đạt, lỗi | Icon tròn nổi có dấu chéo đỏ, kèm chữ |
| Chưa có | Icon tròn nổi có gạch ngang, kèm chữ |
| Đang chạy | Icon tròn lõm có vòng xoay màu chữ chính, kèm tên bước |
| Đang chờ | Icon tròn lõm để trống, kèm tên bước |

Nút có chữ luôn có icon nói đúng việc của nút.

| Kiểu nút | Dùng khi | Ví dụ |
|---|---|---|
| Chính | Việc người dùng tới đây để làm, mỗi vùng tối đa một nút | Hỏi, Cho phép |
| Phụ | Việc đi kèm, làm nhầm không mất gì | Chép, Dừng, Xem thêm |
| Nguy hiểm | Xoá hoặc ghi đè nhiều lựa chọn của người dùng | Đưa tất cả về mặc định |
| Chỉ có icon | Việc nhỏ lặp lại ở nhiều hàng, có tên cho trình đọc màn hình | Về mặc định một mục |

Thứ bấm được mà không có chữ, hoặc chữ chỉ là ký hiệu như `Aa`, luôn có tooltip ghi đúng tên, kèm phím tắt nếu có. Chữ bị cắt bằng dấu ba chấm thì tooltip ghi đủ. Tooltip hiện sau 300 mili giây; đang có một tooltip khác hoặc đi tới bằng `Tab` thì hiện ngay; bấm, cuộn, rời chuột hay `Esc` thì đóng. Tooltip là chip đặc ngược màu với nền, không dùng bong bóng mặc định của trình duyệt.

Hai chức năng khác nhau không dùng chung một icon. Kính lúp dành cho ô Đi tới và ô lọc; Tìm mã dùng `</>`.

Nút nguy hiểm đứng tách khỏi nút khác và phải có xác nhận trước hoặc hoàn tác ngay sau. Màu đỏ dùng chung với "Không đạt".

Trong ô tăng giảm, số và đơn vị nằm chính giữa hai nút. Ô nhập ở mép phải của hàng thì căn chữ sang phải; khi hàng xếp dọc ở chỗ hẹp thì căn trái.

Kết quả đang chọn trong danh sách chỉ nổi lên, chữ đậm hơn, thanh điểm đổi sang xanh minh chứng. Không thêm vạch hay nền màu.

Nhãn và giá trị là hai loại chữ khác nhau, không nối trên một dòng bằng dấu `·`. Mỗi giá trị đứng cùng nhãn của nó, nhãn nhỏ và nhạt, giá trị đậm. Trạng thái trống của một màn dùng dấu ba thanh và nút làm việc tiếp theo, không có câu giải thích; khung bên trong màn chỉ cần nút hoặc một nhãn ngắn như "Chưa có nhận xét".

Các cặp chữ và nền đo ngày 2026-12-24 theo công thức WCAG đều từ 4,5:1 trở lên, thấp nhất là 4,6:1. Riêng diff, chữ chính trên nền dòng và nền chữ đổi từ 6,6:1, dấu `+` `-` từ 5,4:1. Nền chuyển sắc được đo ở cả hai đầu. Chưa đo chữ nằm trên kính mờ.

| Thứ | Giá trị |
|---|---|
| Chữ giao diện | Plus Jakarta Sans |
| Chữ mã, đường dẫn | JetBrains Mono |
| Vùng bấm nhỏ nhất | 24 px |
| Khe giữa các thẻ | 4 px |
| Khe giữa thanh bên và vùng giữa | 8 px |
| Góc thẻ, góc khung ngoài | 16 px, 20 px |
| Chuyển động đóng, mở, trượt | 150, 250, 350 mili giây |

## Logo thương hiệu

Chỗ nào hiện một agent cụ thể thì vẽ logo của hãng làm ra nó: cây, danh sách Agent, tab và đầu tab agent, bảng tạo phiên, Cài đặt Agent, Hook, MCP (kể cả server agent tự khai), thống kê token, danh sách và tab Lịch sử (cả nút "Mở phiên" và tên agent ở từng lượt), Hộp tin và thông báo bật lên. Chỗ nói về agent nói chung, như nút tạo phiên, số agent hay tab Agent, dùng icon agent của bộ icon. Tab Lịch sử giữ icon đồng hồ để phân biệt với phiên đang chạy.

- Kho nằm ở `ui/src/kit/brands.ts`. Thêm hãng là thêm một mục gồm mã, tên, hình, màu, nguồn, giấy phép và chủ thương hiệu; nơi dùng không phải sửa.
- Logo chọn theo trường `family`, không theo tên hay nhãn nhà cung cấp. Phiên cũ, số liệu token và hook dùng mã agent `claude` hoặc `codex`.
- Agent chưa rõ hoặc mã lạ thì hiện ô vuông có dấu hỏi, không mượn logo của hãng khác.
- Logo Antigravity vẽ một màu `#4285F4`; bản gốc nhiều màu.
- opencode chạy model tại máy nên dùng hình máy có sẵn của bộ giao diện, không có logo hãng.
- Logo Claude luôn giữ màu cam `#D97757`. Logo OpenAI mặc định dùng màu đen `#000000` trên nền sáng và trắng `#ffffff` trên nền tối (biến `--fl-logo-mono`). Riêng trong nút chính, nền đảo sáng tối nên logo đơn sắc dùng màu chữ của nút. Giữ nguyên tỉ lệ và không thêm hiệu ứng. Màu logo là màu nhận diện của hãng, không mang nghĩa trạng thái. Nút bị tắt vẫn mờ theo nút như mọi nội dung khác.
- Logo luôn đi cùng tên agent nên trình đọc màn hình bỏ qua nó. Cỡ nhỏ nhất là 12 px.
- Hình nằm sẵn trong bản build, không tải từ mạng.

| Mã | Logo | Nguồn hình | Giấy phép dữ liệu hình | Chủ thương hiệu |
|---|---|---|---|---|
| `claude` | Claude | Simple Icons 16.41.0, `icons/claude.svg` | CC0-1.0 | Anthropic |
| `codex` | OpenAI | Simple Icons 15.22.0, `icons/openai.svg` | CC0-1.0 | OpenAI |

Logo là thương hiệu của từng hãng. FLOW dùng logo để cho biết agent nào đang chạy, như Orca và các công cụ lập trình khác vẫn làm. FLOW không ngụ ý được hãng bảo trợ, và logo không bao giờ to hay nổi hơn logo FLOW. Hình lấy từ Simple Icons (CC0), giữ nguyên tỉ lệ và màu hãng dùng. Người dùng chốt ngày 2026-12-26: không xin phép riêng. Hãng nào yêu cầu gỡ thì bỏ mục của hãng đó khỏi kho, agent sẽ hiện hình trung tính.

## Chuyển động

- Giao diện làm việc chỉ chuyển động khi người dùng thao tác hoặc khi một bước đổi trạng thái.
- Bảng Đi tới giãn ra trong 250 mili giây, nhanh lúc đầu rồi chậm dần, và co về trong 150 mili giây. Đổi dòng đang chọn thì đổi ngay. Bấm mở lại khi bảng đang co thì bảng giãn ra từ chỗ đang dừng.
- Ngoại lệ duy nhất là vòng xoay của bước đang chạy. Mỗi lúc chỉ có một vòng, quay mượt một vòng mỗi giây. Nhiều agent cùng chạy thì chỉ phiên đang xem có vòng quay; các phiên khác và icon trên tab đứng yên. Không còn bước nào chạy thì không còn gì chuyển động.
- Vòng xoay chỉ xoay một lớp riêng nên trình duyệt không phải vẽ lại. Đo ngày 2026-12-24 trên Chrome không giao diện: lúc chỉ có vòng xoay, quay mượt không sắp chữ và không vẽ lại lần nào, còn 12 nấc vẫn cập nhật nhiều hơn. Phần GPU khi model đang chạy chưa đo.
- Bước xong thì vòng xoay dừng ở góc đang quay rồi khép kín, đổi xanh lá thành dấu tick. Icon nổi lên: phồng nhẹ tới khoảng 1,14 lần rồi về cỡ cũ trong 350 mili giây, nền lõm mờ dần thành nền nổi. Đường nối chạy xuống, và vòng xoay của bước kế chỉ hiện khi icon trước đã nổi xong.
- Lúc chuyển bước, chữ đổi độ đậm ngay một lần, không đổi dần, để chữ không phải sắp lại ở mỗi khung hình.
- Trang giới thiệu dùng GSAP cho màn mở đầu và các đoạn theo tay cuộn.
- Người dùng bật giảm chuyển động hoặc giảm trong suốt thì nhận trang tĩnh, nền đặc, đủ nội dung.

## Chưa có

- Chỗ của dải ngữ cảnh trong Workspace. Bản hai cột cũ không còn dùng; phần duyệt sửa chỉ có sau M4.
- Bản duyệt cho trang máy và model, trang thống kê, đang tải và lỗi.
- Số đo vòng xoay mượt có làm model sinh chữ chậm đi không, đo khi model đang chạy trên máy thật.
- Số đo thật về độ mượt và mức dùng GPU, kiểm trong ứng dụng Safari, bằng VoiceOver và trên màn hình cảm ứng thật.
