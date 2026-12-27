use std::collections::HashMap;
use std::sync::LazyLock;

use unicode_normalization::UnicodeNormalization;

use crate::text::{fold, terms};

const MAX_PHRASE_WORDS: usize = 4;

static TRANSLATIONS: LazyLock<HashMap<String, Vec<String>>> = LazyLock::new(|| {
    let mut translations: HashMap<String, Vec<String>> = HashMap::new();
    for &(phrase, english) in VOCABULARY {
        let words = terms(english);
        if phrase.contains(' ') && !phrase.is_ascii() {
            let aliases = translations.entry(fold(phrase)).or_default();
            aliases.extend(words.iter().cloned());
        }
        translations.insert(phrase.to_owned(), words);
    }
    translations
});

pub(crate) fn expand(query: &str, wanted: &mut Vec<String>) {
    let normalized = query.to_lowercase().nfc().collect::<String>();
    for part in normalized.split(|c: char| !c.is_alphanumeric() && !c.is_whitespace() && c != '_') {
        let words = part.split_whitespace().collect::<Vec<_>>();
        let mut rest = words.as_slice();
        while !rest.is_empty() {
            if let Some((size, translations)) = longest_match(rest) {
                for word in translations {
                    if !wanted.contains(word) {
                        wanted.push(word.clone());
                    }
                }
                rest = &rest[size..];
            } else {
                rest = &rest[1..];
            }
        }
    }
}

fn longest_match(words: &[&str]) -> Option<(usize, &'static [String])> {
    for size in (1..=words.len().min(MAX_PHRASE_WORDS)).rev() {
        let phrase = words[..size].join(" ");
        if let Some(matches) = TRANSLATIONS.get(&phrase) {
            return Some((size, matches));
        }
        if size > 1
            && !phrase.is_ascii()
            && let Some(matches) = TRANSLATIONS.get(&fold(&phrase))
        {
            return Some((size, matches));
        }
    }
    None
}

const VOCABULARY: &[(&str, &str)] = &[
    ("ẩn", "hide hidden"),
    ("an toàn", "safe secure"),
    ("băm", "hash"),
    ("ảnh", "image"),
    ("bản dịch", "translation"),
    ("bản đồ", "map"),
    ("bản dựng", "build"),
    ("bản ghi", "record"),
    ("bàn phím", "keyboard"),
    ("bảng", "table"),
    ("bảng băm", "hashmap"),
    ("bằng nhau", "equal"),
    ("băng thông", "bandwidth"),
    ("bảo mật", "security"),
    ("bật", "enable"),
    ("bắt buộc", "required"),
    ("bắt đầu", "start"),
    ("bất đồng bộ", "async"),
    ("bắt tay", "handshake"),
    ("bí mật", "secret"),
    ("biến", "variable"),
    ("biên dịch", "compile"),
    ("biến môi trường", "env"),
    ("biểu mẫu", "form"),
    ("biểu thức", "expression"),
    ("biểu thức chính quy", "regex"),
    ("bộ đếm", "counter"),
    ("bộ đệm", "buffer"),
    ("bộ nhớ", "memory"),
    ("bộ nhớ đệm", "cache"),
    ("bổ sung", "append"),
    ("bộ thu gom rác", "garbage collector"),
    ("cài đặt", "settings install"),
    ("cảnh báo", "warning warn"),
    ("cập nhật", "update"),
    ("cấp phát", "allocate allocation"),
    ("cấp quyền", "grant authorize"),
    ("cắt", "trim truncate"),
    ("cấu hình", "config configuration"),
    ("cây", "tree"),
    ("chạy", "run"),
    ("chèn", "insert"),
    ("chỉ mục", "index"),
    ("chỉ số", "index"),
    ("chờ", "wait"),
    ("cho phép", "allow"),
    ("chọn", "select"),
    ("chữ hoa", "uppercase"),
    ("chữ ký", "signature"),
    ("chiều cao", "height"),
    ("chiều rộng", "width"),
    ("chu kỳ", "interval period polling"),
    ("chuột", "mouse"),
    ("chữ thường", "lowercase"),
    ("chứng chỉ", "certificate cert"),
    ("chứng thực", "certificate authentication"),
    ("chuỗi", "string str"),
    ("chuỗi con", "substring"),
    ("chuyển đổi", "convert transform"),
    ("chuyển hướng", "redirect"),
    ("cơ sở dữ liệu", "database db"),
    ("cố định", "fixed freeze"),
    ("con trỏ", "pointer cursor"),
    ("cổng", "port"),
    ("công việc", "job"),
    ("công thức", "formula"),
    ("cột", "column"),
    ("cú pháp", "syntax"),
    ("cửa sổ", "window"),
    ("đăng ký", "register subscribe"),
    ("đăng nhập", "login signin"),
    ("đăng xuất", "logout signout"),
    ("cuộn", "scroll"),
    ("dán", "paste"),
    ("danh sách", "list"),
    ("đảo ngược", "reverse"),
    ("đặt lại", "reset"),
    ("dấu phân cách", "separator delimiter"),
    ("đầu ra", "output"),
    ("dấu thời gian", "timestamp"),
    ("đầu vào", "input"),
    ("đệ quy", "recursive"),
    ("di chuyển", "move"),
    ("địa chỉ", "address addr"),
    ("dịch vụ", "service"),
    ("điểm cuối", "endpoint"),
    ("điều kiện", "condition"),
    ("định dạng", "format"),
    ("định danh", "identifier id"),
    ("định tuyến", "route router"),
    ("độ dài", "length len"),
    ("độ trễ", "latency"),
    ("đọc", "read"),
    ("đợi", "wait"),
    ("đối số", "argument arg"),
    ("đổi tên", "rename"),
    ("đối tượng", "object"),
    ("đóng", "close"),
    ("dòng", "line row"),
    ("đồng bộ", "sync"),
    ("dòng lệnh", "cli command"),
    ("đồng thời", "concurrent concurrency"),
    ("dữ liệu", "data"),
    ("dừng", "stop"),
    ("dung lượng", "capacity size"),
    ("đường dẫn", "path"),
    ("ép kiểu", "cast coerce"),
    ("ghi", "write"),
    ("ghi đè", "override overwrite"),
    ("ghi nhật ký", "log"),
    ("giá trị", "value"),
    ("giải mã", "decrypt decode"),
    ("giải nén", "decompress unzip"),
    ("giải phóng", "free release"),
    ("giao dịch", "transaction"),
    ("giao diện", "interface ui"),
    ("giao thức", "protocol"),
    ("giây", "seconds"),
    ("giới hạn", "limit"),
    ("giới hạn tốc độ", "rate limit"),
    ("gỡ lỗi", "debug"),
    ("gói", "package"),
    ("gói tin", "packet"),
    ("gộp", "merge"),
    ("gửi", "send"),
    ("hàm", "function fn"),
    ("hàng đợi", "queue"),
    ("hằng số", "constant const"),
    ("hết giờ", "timeout"),
    ("hết hạn", "expire expiration"),
    ("hết hiệu lực", "expire"),
    ("hiển thị", "display show render"),
    ("hình ảnh", "image"),
    ("hoàn tác", "rollback undo"),
    ("hợp lệ", "valid"),
    ("hộp thoại", "dialog"),
    ("hủy", "cancel abort"),
    ("huỷ", "cancel abort"),
    ("huỷ bỏ", "cancel abort"),
    ("hủy đăng ký", "unsubscribe"),
    ("kéo thả", "drag drop"),
    ("kết nối", "connection connect"),
    ("kết quả", "result"),
    ("kết thúc", "end finish"),
    ("khác biệt", "diff"),
    ("kho mã", "repository repo"),
    ("khoá", "key lock"),
    ("khóa", "key lock"),
    ("khoá công khai", "public key"),
    ("khoá riêng", "private key"),
    ("khoảng cách", "distance"),
    ("khoảng thời gian", "duration interval"),
    ("khoảng trắng", "whitespace"),
    ("khởi động", "start startup"),
    ("khôi phục", "restore recover"),
    ("khởi tạo", "init initialize new"),
    ("không hợp lệ", "invalid"),
    ("khớp", "match"),
    ("kí tự", "character char"),
    ("kích hoạt", "activate"),
    ("kích thước", "size"),
    ("kiểm thử", "test"),
    ("kiểm tra", "check validate"),
    ("kiểu", "type"),
    ("làm tròn", "round rounding"),
    ("kiểu dữ liệu", "type"),
    ("ký", "sign"),
    ("ký tự", "character char"),
    ("làm mới", "refresh"),
    ("lần thử", "attempt"),
    ("lắng nghe", "listen listener"),
    ("lặp", "iterate loop"),
    ("lập lịch", "schedule"),
    ("lệnh", "command"),
    ("lọc", "filter"),
    ("lỗi", "error"),
    ("lớp", "class"),
    ("lựa chọn", "selection option"),
    ("lược đồ", "schema"),
    ("luồng", "stream thread"),
    ("luồng dữ liệu", "stream"),
    ("lưu", "save store"),
    ("lưu trữ", "storage store"),
    ("mã hoá", "encrypt encode"),
    ("mã nguồn", "source code"),
    ("mã thông báo", "token"),
    ("mã trạng thái", "status code"),
    ("mặc định", "default"),
    ("màn hình", "screen"),
    ("mảng", "array"),
    ("mạng", "network"),
    ("mật khẩu", "password"),
    ("mẫu", "pattern template"),
    ("màu sắc", "color"),
    ("máy chủ", "server"),
    ("máy khách", "client"),
    ("mili giây", "milliseconds"),
    ("mở", "open"),
    ("mở khoá", "unlock"),
    ("múi giờ", "timezone"),
    ("nạp", "load"),
    ("nén", "compress"),
    ("ngăn xếp", "stack"),
    ("ngắt kết nối", "disconnect"),
    ("ngẫu nhiên", "random"),
    ("ngày", "date day"),
    ("ngày giờ", "datetime"),
    ("ngoại lệ", "exception"),
    ("ngôn ngữ", "language locale"),
    ("ngữ cảnh", "context"),
    ("người dùng", "user"),
    ("nhận", "receive recv"),
    ("nhãn", "label"),
    ("nhánh", "branch"),
    ("nhấp", "click"),
    ("nhật ký", "log"),
    ("nhóm", "group"),
    ("nối", "join concat"),
    ("nội dung", "content"),
    ("nút", "node button"),
    ("phân biệt hoa thường", "case sensitive"),
    ("phản hồi", "response"),
    ("phần mở rộng", "extension"),
    ("phân quyền", "authorization"),
    ("phần thân", "body"),
    ("phân tích", "parse"),
    ("phân tích cú pháp", "parse parser"),
    ("phân trang", "pagination page"),
    ("phần tử", "element item"),
    ("phát hành", "release"),
    ("phiên", "session"),
    ("phiên bản", "version"),
    ("phiên làm việc", "session"),
    ("phím tắt", "shortcut"),
    ("phụ thuộc", "dependency"),
    ("phương thức", "method"),
    ("proxy ngược", "proxy"),
    ("quá hạn", "timeout"),
    ("quyền", "permission access"),
    ("rỗng", "empty"),
    ("sao chép", "copy clone"),
    ("sao lưu", "backup"),
    ("sắp xếp", "sort order"),
    ("số lần", "attempts count"),
    ("số lượng", "count"),
    ("song song", "parallel"),
    ("số nguyên", "integer int"),
    ("so sánh", "compare"),
    ("số thực", "float"),
    ("số trang", "page"),
    ("sự kiện", "event"),
    ("tác vụ", "task"),
    ("tách", "split"),
    ("tài khoản", "account"),
    ("tải lại", "reload"),
    ("tải lên", "upload"),
    ("tài nguyên", "resource"),
    ("tải xuống", "download"),
    ("tần suất", "frequency rate"),
    ("tạo", "create"),
    ("tập hợp", "set"),
    ("tập tin", "file"),
    ("tắt", "disable off"),
    ("tên đăng nhập", "username"),
    ("tên miền", "domain"),
    ("tên tệp", "filename file"),
    ("tệp", "file"),
    ("tham chiếu", "reference ref"),
    ("tham số", "parameter param"),
    ("thành công", "success"),
    ("thanh tiến độ", "progress bar gauge"),
    ("thất bại", "fail failure"),
    ("thay đổi", "change"),
    ("thay thế", "replace"),
    ("thêm", "add append"),
    ("theo dõi", "track monitor"),
    ("thiết lập", "setup"),
    ("thời điểm", "timestamp"),
    ("thời gian", "time"),
    ("thời hạn", "deadline"),
    ("thông báo", "notification message"),
    ("thông báo lỗi", "error message"),
    ("thông điệp", "message"),
    ("thu phóng", "resize scale zoom"),
    ("thu hồi", "revoke"),
    ("thử lại", "retry retries"),
    ("thư mục", "directory folder"),
    ("thử nghiệm", "test"),
    ("thứ tự", "order"),
    ("thư viện", "library"),
    ("thực thi", "execute"),
    ("thuộc tính", "property attribute"),
    ("tiến trình", "process"),
    ("tỉ lệ", "ratio"),
    ("tỷ lệ", "ratio"),
    ("tỉ lệ khung hình", "aspect ratio"),
    ("tỷ lệ khung hình", "aspect ratio"),
    ("tiêu đề", "header title"),
    ("tìm", "find search"),
    ("tìm kiếm", "search find"),
    ("tin nhắn", "message"),
    ("tốc độ", "rate speed"),
    ("tối đa", "max maximum"),
    ("tối thiểu", "min minimum"),
    ("tra cứu", "lookup"),
    ("trả lời", "reply response"),
    ("trả về", "return"),
    ("trang", "page"),
    ("trạng thái", "state status"),
    ("trạng thái ban đầu", "initial state"),
    ("trì hoãn", "delay backoff"),
    ("triển khai", "deploy implement"),
    ("trung gian", "middleware"),
    ("trường", "field"),
    ("truy cập", "access"),
    ("truy vấn", "query"),
    ("từ chối", "deny reject"),
    ("tương đối", "relative"),
    ("tuỳ chọn", "option optional"),
    ("tuyến đường", "route"),
    ("tuyệt đối", "absolute"),
    ("ví dụ", "example"),
    ("vị trí", "position"),
    ("vô hiệu hoá", "disable"),
    ("vòng lặp", "loop"),
    ("xác minh", "verify"),
    ("xác thực", "authenticate auth validate"),
    ("xóa", "delete remove"),
    ("xoá", "delete remove"),
    ("xử lý", "handle handler process"),
    ("xuống dòng", "newline"),
    ("yêu cầu", "request"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mỗi_mục_từ_đều_tra_được_và_không_trùng_cụm() {
        let mut seen = std::collections::HashSet::new();
        assert!(VOCABULARY.len() >= 150);
        for &(phrase, english) in VOCABULARY {
            assert!(seen.insert(phrase), "{phrase}");
            let mut expanded = Vec::new();
            expand(phrase, &mut expanded);
            assert_eq!(expanded, crate::text::query_terms(english), "{phrase}");
        }
    }

    #[test]
    fn cụm_dài_nhất_được_ưu_tiên_và_không_lặp_từ_gốc() {
        let mut wanted = terms("cache");
        expand("bộ nhớ đệm, bộ đếm và bộ đệm", &mut wanted);
        assert_eq!(wanted, terms("cache counter buffer"));
    }
}
