use std::fs;
use std::path::Path;

use flow_local::search::search;
use flow_local::workspace::{SkipReason, Workspace};
use tempfile::TempDir;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn paths(workspace: &Workspace) -> Vec<&str> {
    workspace
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect()
}

#[test]
fn con_trỏ_tìm_kiếm_cũ_thiếu_thứ_tự_kết_quả_phải_tìm_lại() {
    use flow_local::{error::ErrorCode, page::Listing, search::SearchQuery};

    let root = TempDir::new().unwrap();
    write(root.path(), "one.md", "loan");
    write(root.path(), "two.md", "loan renew");
    let workspace = Workspace::scan(root.path()).unwrap();
    let files = &workspace.files;
    let mut query = SearchQuery::new("loan").unwrap();
    for expanded in [false, true] {
        let legacy = if expanded {
            query.add_keywords(&["renew".to_owned()]);
            Listing::new(&("loan", query.added_terms()), files)
        } else {
            Listing::new("loan", files)
        };
        let cursor = legacy.page(0, 1, 2).next_cursor.unwrap();
        assert_eq!(
            query.page(files, 1, Some(&cursor)).unwrap_err().code,
            ErrorCode::CursorInvalid
        );
    }
}

#[test]
fn tìm_thấy_schema_và_cấu_hình_chứ_không_chỉ_mã_nguồn() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "prisma/schema.prisma",
        "model RefreshToken { id String }",
    );
    write(root.path(), "config/app.yaml", "refresh_token_ttl: 30");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "refreshToken", 5);
    let found: Vec<&str> = hits.iter().map(|hit| hit.path.as_str()).collect();
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn dòng_cuối_của_đoạn_nhiều_dòng_dài_vẫn_tìm_được() {
    let root = TempDir::new().unwrap();
    let mut lines = vec![format!("let filler = \"{}\";", "x ".repeat(150)); 100];
    lines[99] = "fn revoke_sessions() {}".to_owned();
    write(root.path(), "src/auth.rs", &lines.join("\n"));
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "revokeSessions", 5);
    assert!(hits[0].start_line <= 100 && hits[0].end_line == 100);
    assert!(hits[0].text.contains("revoke_sessions"));
}

#[test]
fn bí_mật_trong_mã_bị_che_nhưng_tệp_vẫn_tìm_được() {
    let root = TempDir::new().unwrap();
    let value = "z".repeat(20);
    write(
        root.path(),
        "src/config.ts",
        &format!("export function loadRuntime() {{}}\nconst apiKey = \"{value}\"\nconst after = 1"),
    );
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "loadRuntime", 5);
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].text.contains(&value));
    assert!(hits[0].text.contains("after"));
    assert_eq!(workspace.redacted_lines, 1);
}

#[test]
fn tệp_bí_mật_bị_bỏ_qua_và_được_đếm() {
    let root = TempDir::new().unwrap();
    for path in [
        "BE.env/production.txt",
        "deploy/prod.env",
        "certs/server.pem",
        "credentials.json",
    ] {
        write(root.path(), path, "refreshToken");
    }
    write(root.path(), "lib/secrets.mjs", "export const scan = 1");
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(paths(&workspace), ["lib/secrets.mjs"]);
    assert_eq!(workspace.skipped[&SkipReason::SecretPath], 4);
}

#[test]
fn tôn_trọng_gitignore_và_bỏ_thư_mục_build() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".gitignore", "private/\n");
    write(root.path(), "private/a.ts", "x");
    write(root.path(), "node_modules/b/index.js", "x");
    write(root.path(), "src/c.ts", "x");
    write(root.path(), "logo.bin", "a\0b");
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(paths(&workspace), ["src/c.ts"]);
    assert_eq!(workspace.skipped[&SkipReason::NotText], 1);
}

#[cfg(unix)]
#[test]
fn liên_kết_tượng_trưng_không_dẫn_ra_ngoài_workspace() {
    let outside = TempDir::new().unwrap();
    write(outside.path(), "private.ts", "outsideSymbol");
    let root = TempDir::new().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("private.ts"), root.path().join("a.ts"))
        .unwrap();
    assert!(Workspace::scan(root.path()).unwrap().files.is_empty());
}

#[test]
fn không_có_từ_khớp_thì_trả_rỗng() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.ts", "export const total = 1");
    let workspace = Workspace::scan(root.path()).unwrap();
    assert!(search(&workspace.files, "absentSymbol", 5).is_empty());
}

#[test]
fn bí_mật_không_nháy_trong_tệp_cấu_hình_bị_che() {
    let root = TempDir::new().unwrap();
    let value = "z".repeat(12);
    write(
        root.path(),
        "deploy/app.yaml",
        &format!(
            "db_password: {value}\nenv:\n  - JWT_SECRET={value}\n  - API_KEY=${{API_KEY}}\ntoken_ttl_seconds: 30\n"
        ),
    );
    write(root.path(), "src/a.ts", "const token = createToken(user)");
    let workspace = Workspace::scan(root.path()).unwrap();
    let config = &workspace.files[0].lines;
    assert_eq!(config[0], "[redacted]");
    assert_eq!(config[2], "[redacted]");
    assert_eq!(config[3], "  - API_KEY=${API_KEY}");
    assert_eq!(config[4], "token_ttl_seconds: 30");
    assert_eq!(
        workspace.files[1].lines[0],
        "const token = createToken(user)"
    );
}

#[test]
fn tệp_ẩn_và_thư_mục_build_không_được_đọc_nhưng_được_đếm() {
    let repo = TempDir::new().unwrap();
    write(repo.path(), "a.rs", "fn main() {}");
    write(repo.path(), ".npmrc", "plain");
    write(repo.path(), ".eslintrc", "plain");
    write(repo.path(), ".cache/x/y.rs", "fn hidden() {}");
    write(repo.path(), "build/z.rs", "fn built() {}");
    write(repo.path(), ".git/config", "internal");
    let workspace = Workspace::scan(repo.path()).unwrap();
    assert_eq!(paths(&workspace), ["a.rs"]);
    assert_eq!(workspace.skipped[&SkipReason::Hidden], 2);
    assert_eq!(workspace.skipped[&SkipReason::SecretPath], 1);
    assert_eq!(workspace.skipped[&SkipReason::BuildDirectory], 1);
}

#[test]
fn che_giá_trị_trực_tiếp_trong_shell_nhưng_giữ_tham_chiếu() {
    let root = TempDir::new().unwrap();
    let fake = "x".repeat(12);
    for name in ["deploy.sh", "local.bash", "run"] {
        write(
            root.path(),
            name,
            &format!(
                "#!/usr/bin/env bash\nexport DB_PASSWORD={fake}\nAPI_KEY={fake}\nTOKEN=$1\nPASSWORD=$(cmd)\nexport TOKEN=${{TOKEN}}\nexport TOKEN=abc\n"
            ),
        );
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(workspace.redacted_lines, 9);
    for f in &workspace.files {
        assert_eq!(
            f.lines[1..],
            [
                "[redacted]",
                "[redacted]",
                "TOKEN=$1",
                "PASSWORD=$(cmd)",
                "export TOKEN=${TOKEN}",
                "[redacted]"
            ]
        );
    }
}

#[cfg(unix)]
#[test]
fn từ_chối_đường_dẫn_có_ký_tự_điều_khiển_mà_không_in_tên_tệp() {
    for path in [
        "private\x1b[2J.rs",
        "private\n## Source.rs",
        "private\u{202e}/code.rs",
        "private\u{2066}.rs",
        "private\u{2028}.rs",
    ] {
        let root = TempDir::new().unwrap();
        write(root.path(), path, "fn example() {}");
        let error = Workspace::scan(root.path()).unwrap_err();
        assert_eq!(
            error.code,
            flow_local::error::ErrorCode::WorkspaceUnreadable
        );
        assert!(error.to_string().contains("control"));
        assert!(!error.to_string().contains("private"));
        assert!(error.causes().is_empty());
    }
}

#[test]
fn context_cảnh_báo_khi_tệp_có_hơn_hai_đoạn_khớp() {
    let root = TempDir::new().unwrap();
    write(root.path(), "loan.rs", &"fn loan() {}\n".repeat(168));
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_flow-local"))
        .args(["context", "loan", "--json", "--repo"])
        .arg(root.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    let reply: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        reply["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["code"] == "results_capped")
    );
}

#[test]
fn che_biến_thể_shell_và_giữ_tham_chiếu_thuần() {
    let root = TempDir::new().unwrap();
    let sample = "x".repeat(16);
    let sensitive = format!(
        r#"cd /app&&DB_PASSWORD={sample} ./run
(DB_PASSWORD={sample} ./run)
docker run -e "DB_PASSWORD={sample}" img
export "DB_PASSWORD={sample}"
sh -c 'DB_PASSWORD={sample} ./run'
mysql --password={sample}
DB_PASSWORD=${{DB_PASSWORD:-{sample}}}
TOKEN="${{TOKEN:-{sample}}}"
export DB_TOKEN='${sample}'
DB_PASSWORD=$'{sample}'
DB_PASSWORD+={sample}
DB_PASSWORD=$PREFIX-{sample}
cat <<END
password: {sample}
password = {sample}
END"#
    );
    let safe = r#"MAX_TOKENS=1024
TOKEN_COUNT=0
TOKEN_FILE=/run/secrets/token
SECRET_NAME=app-config
PASSWORD=`pass show db`
PASSWORD="${DB_PASSWORD}"
ACCESS_TOKEN="$(get-token)""#;
    write(root.path(), "deploy.sh", &format!("{sensitive}\n{safe}"));
    let workspace = Workspace::scan(root.path()).unwrap();
    let lines = &workspace.files[0].lines;
    assert!(!lines.join("\n").contains(&sample));
    assert_eq!(
        &lines[sensitive.lines().count()..],
        safe.lines().collect::<Vec<_>>()
    );
    assert_eq!(workspace.redacted_lines, 14);
}

#[test]
fn che_token_có_mẫu_rõ_trong_tên_và_tham_chiếu_shell() {
    let root = TempDir::new().unwrap();
    let value = format!("ghp_{}", "x".repeat(20));
    write(
        root.path(),
        "deploy.sh",
        &format!("SECRET_NAME={value}\nTOKEN=${value}\nSECRET_NAME=app-config"),
    );
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(
        workspace.files[0].lines,
        ["[redacted]", "[redacted]", "SECRET_NAME=app-config"]
    );
}

#[cfg(unix)]
#[test]
fn từ_chối_đường_dẫn_không_thể_biểu_diễn_chính_xác_kể_cả_khi_không_trùng() {
    use std::os::unix::ffi::OsStrExt;
    let check = |name: &[u8]| {
        let root = TempDir::new().unwrap();
        fs::write(
            root.path().join(std::ffi::OsStr::from_bytes(name)),
            "fn test() {}",
        )
        .unwrap();
        assert!(Workspace::scan(root.path()).is_err());
    };
    check(br"a\b.rs");
    #[cfg(target_os = "linux")]
    check(b"a\xff.rs");
}

#[test]
fn câu_tiếng_việt_ưu_tiên_mã_tiếng_anh_hơn_bản_dịch() {
    let root = TempDir::new().unwrap();
    let question = "Giới hạn thử lại khi hết hạn";
    write(
        root.path(),
        "src/request.ts",
        "function retryLimit(expired: boolean) {}",
    );
    for path in [
        "locales/vi.ts",
        "lib/locale/vi.js",
        "i18n/vi.json",
        "lang/vi.rs",
        "ui/messages.ts",
    ] {
        write(root.path(), path, question);
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, question, 10);
    assert_eq!(hits[0].path, "src/request.ts");
    assert_eq!(hits.len(), 6);
}

#[test]
fn cụm_dài_và_các_cách_đặt_dấu_đều_tìm_được_định_danh() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/storage.ts", "function encryptCache() {}");
    let workspace = Workspace::scan(root.path()).unwrap();
    for query in ["bộ nhớ đệm", "bo nho dem", "MÃ HOÁ", "mã hóa"] {
        assert_eq!(search(&workspace.files, query, 5).len(), 1, "{query}");
    }
}

#[test]
fn từ_gốc_có_trọng_số_cao_hơn_từ_mở_rộng() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", "file");
    write(root.path(), "b.rs", "tệp");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "tệp", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].path, "b.rs");
    assert!(hits[0].score > hits[1].score);
    assert_eq!(search(&workspace.files, "file", 5).len(), 1);
}

#[test]
fn bản_dịch_vẫn_hiện_khi_chỉ_nó_khớp() {
    let root = TempDir::new().unwrap();
    write(root.path(), "locales/vi.ts", "Đã hết hạn");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "hết hạn", 5);
    assert_eq!(hits[0].path, "locales/vi.ts");
}

#[test]
fn bản_dựng_trùng_đường_dẫn_xếp_sau_nguồn() {
    let root = TempDir::new().unwrap();
    for path in ["api/view.cjs", "src/api/view.ts", "other/view.js"] {
        write(root.path(), path, "function renderView() {}");
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "renderView", 5);
    let paths: Vec<_> = hits.iter().map(|hit| hit.path.as_str()).collect();
    assert_eq!(paths, ["other/view.js", "src/api/view.ts", "api/view.cjs"]);
    assert_eq!(hits[0].score, hits[1].score);
    assert!(hits[1].score > hits[2].score);
}

#[test]
fn bản_dựng_của_bản_dịch_vẫn_xếp_sau_nguồn_trong_cùng_gói() {
    let root = TempDir::new().unwrap();
    for path in ["pkg/src/lang/vi.ts", "pkg/lang/vi.cjs"] {
        write(root.path(), path, "Gửi lại");
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "Gửi lại", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].path, "pkg/src/lang/vi.ts");
    assert!(hits[0].score > hits[1].score);
}

#[test]
fn tìm_kiếm_không_mở_thư_mục_dist() {
    let root = TempDir::new().unwrap();
    write(root.path(), "dist/loader.mjs", "function load() {}");
    write(root.path(), "src/loader.ts", "function load() {}");
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(paths(&workspace), ["src/loader.ts"]);
    assert_eq!(workspace.skipped[&SkipReason::BuildDirectory], 1);
}

fn body(prefix: &str, count: usize) -> String {
    (0..count)
        .map(|n| format!("    let {prefix}_{n} = {n};\n"))
        .collect()
}

fn spans(workspace: &Workspace, query: &str) -> Vec<(usize, usize)> {
    search(&workspace.files, query, 10)
        .iter()
        .map(|hit| (hit.start_line, hit.end_line))
        .collect()
}

#[test]
fn đoạn_bám_đúng_hàm_kèm_chú_thích_và_thuộc_tính() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "use std::fmt;\n\nfn first() {{\n{}}}\n\n/// Drops every session.\n#[inline]\npub fn revoke(\n    id: u32,\n) -> bool {{\n{}}}\n\nfn last() {{\n{}}}\n",
        body("alpha", 12),
        body("beta", 5),
        body("gamma", 12),
    );
    write(root.path(), "src/session.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "revoke"), [(18, 28)]);
    let hits = search(&workspace.files, "revoke", 1);
    assert!(hits[0].text.starts_with("/// Drops every session."));
    assert!(hits[0].text.ends_with('}'));
}

#[test]
fn phương_thức_là_một_đoạn_trong_từng_ngôn_ngữ() {
    let filler = |line: &str| format!("{line}\n").repeat(20);
    let cases = [
        (
            "a.rs",
            format!(
                "impl Store {{\n    fn open(&self) {{\n{0}    }}\n\n    fn evict(&self) {{\n{0}    }}\n}}\n",
                filler("        step();")
            ),
            (25, 46),
        ),
        (
            "a.ts",
            format!(
                "export class Store {{\n  open() {{\n{0}  }}\n\n  private async evict<T>(id: T): Promise<void> {{\n{0}  }}\n}}\n",
                filler("    step();")
            ),
            (25, 46),
        ),
        (
            "a.py",
            format!(
                "class Store:\n    def open(self):\n{0}\n    @cached\n    def evict(self):\n{0}",
                filler("        step()")
            ),
            (24, 45),
        ),
        (
            "a.go",
            format!(
                "package store\n\nfunc (s *Store) Open() {{\n{0}}}\n\nfunc (s *Store) Evict() {{\n{0}}}\n",
                filler("\tstep()")
            ),
            (26, 47),
        ),
    ];
    for (path, text, expected) in cases {
        let root = TempDir::new().unwrap();
        write(root.path(), path, &text);
        let workspace = Workspace::scan(root.path()).unwrap();
        assert_eq!(spans(&workspace, "evict"), [expected], "{path}");
    }
}

#[test]
fn hàm_dài_bị_chia_thành_các_đoạn_có_chồng_lấp() {
    let root = TempDir::new().unwrap();
    let mut lines = vec!["    step();".to_owned(); 98];
    lines[4] = "    early_marker();".to_owned();
    lines[54] = "    late_marker();".to_owned();
    write(
        root.path(),
        "src/long.rs",
        &format!(
            "const LIMIT: u32 = 1;\n\nfn before() {{}}\n\nfn long() {{\n{}\n}}\n\nfn after() {{}}\n",
            lines.join("\n")
        ),
    );
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "earlyMarker")[0], (5, 44));
    assert_eq!(spans(&workspace, "lateMarker")[0], (37, 76));
    let long = spans(&workspace, "long step");
    assert!(
        long.iter()
            .all(|(start, end)| *start >= 5 && *end <= 104 && end - start < 40),
        "{long:?}"
    );
}

#[test]
fn căn_đoạn_trong_hàm_sau_dòng_trống_gần_nhất_không_dồn_độ_lùi() {
    let root = TempDir::new().unwrap();
    let mut lines = vec!["    work();"; 100];
    lines[0] = "fn other() {}";
    lines[1] = "#[inline]";
    lines[2] = "fn handle() {";
    lines[28] = "  ";
    lines[50] = "    middle();";
    lines[60] = "";
    lines[62] = "\t";
    lines[90] = "    ending();";
    lines[99] = "}";
    write(root.path(), "src/lib.rs", &lines.join("\n"));
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "middle"), [(30, 69)]);
    assert_eq!(spans(&workspace, "ending"), [(64, 100)]);
}

#[test]
fn căn_đoạn_văn_bản_trong_bốn_dòng_mà_không_mất_đuôi() {
    let root = TempDir::new().unwrap();
    for (blank, count, start) in [(28, 68, 29), (27, 68, 33), (28, 69, 33), (32, 72, 33)] {
        let mut lines = vec!["content"; count];
        lines[blank - 1] = "";
        lines[count - 1] = "sentinel";
        write(root.path(), "notes.md", &lines.join("\n"));
        let workspace = Workspace::scan(root.path()).unwrap();
        assert_eq!(spans(&workspace, "sentinel"), [(start, count)]);
    }
}

#[test]
fn tệp_không_nhận_diện_được_quay_về_cửa_sổ_bốn_mươi_dòng() {
    let root = TempDir::new().unwrap();
    let mut lines = vec!["plain words"; 100];
    lines[70] = "lonely marker";
    for path in ["notes.md", "plain.rs"] {
        write(root.path(), path, &lines.join("\n"));
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "lonely"), [(65, 100), (65, 100)]);
}

#[test]
fn đoạn_có_tên_khai_báo_khớp_truy_vấn_được_cộng_điểm() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", "fn apply() { retry }");
    write(root.path(), "b.rs", "fn retry() { apply }");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "retry", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].path, "b.rs");
    assert!(hits[0].score > hits[1].score);
}

#[test]
fn tên_khai_báo_khớp_từ_gốc_xếp_trên_tên_khớp_từ_mở_rộng() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", "fn file() {}");
    write(root.path(), "b.rs", "fn tệp() {}");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "tệp", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].path, "b.rs");
    assert!(hits[0].score > hits[1].score);
}

#[test]
fn dòng_bị_che_không_cắt_đôi_hàm() {
    let root = TempDir::new().unwrap();
    let value = "z".repeat(20);
    let text = format!(
        "fn first() {{\n{0}}}\n\nfn connect() {{\n    let password = \"{value}\";\n{0}}}\n",
        body("alpha", 20)
    );
    write(root.path(), "src/db.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(workspace.redacted_lines, 1);
    assert_eq!(spans(&workspace, "connect"), [(24, 46)]);
}

#[test]
fn hằng_liền_nhau_chung_một_đoạn_và_tên_nào_cũng_được_cộng_điểm() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "const MAX_RETRY: u32 = 3;\nconst MAX_WAIT: u32 = 9;\n\nfn run() {{\n{}}}\n",
        body("MAX_WAIT", 40)
    );
    write(root.path(), "src/limits.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "MAX_RETRY")[0], (1, 2));
    assert_eq!(spans(&workspace, "MAX_WAIT")[0], (1, 2));
}

#[test]
fn hàm_trong_module_và_namespace_dài_vẫn_là_đoạn_riêng() {
    for (path, opening, keyword) in [
        ("a.rs", "mod store {", "pub fn"),
        ("a.ts", "export namespace Store {", "export function"),
    ] {
        let root = TempDir::new().unwrap();
        let filler = "        step();\n".repeat(20);
        let text = format!(
            "{opening}\n    {keyword} open() {{\n{filler}    }}\n\n    {keyword} evict() {{\n{filler}    }}\n}}\n"
        );
        write(root.path(), path, &text);
        let workspace = Workspace::scan(root.path()).unwrap();
        assert_eq!(spans(&workspace, "evict"), [(25, 46)], "{path}");
    }
}

#[test]
fn tìm_thao_tác_nhập_liệu_và_kích_thước_ảnh_bằng_tiếng_việt() {
    let root = TempDir::new().unwrap();
    for (path, body) in [
        ("a.rs", "fn paste_from_clipboard() {}"),
        ("b.rs", "fn scroll_mouse_wheel() {}"),
        (
            "c.rs",
            "fn resize_image(width: u32, height: u32, aspect_ratio: f32) {}",
        ),
    ] {
        write(root.path(), path, body);
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    for (query, path) in [
        ("dán", "a.rs"),
        ("cuộn chuột", "b.rs"),
        ("chuột", "b.rs"),
        ("cuộn", "b.rs"),
        ("chieu rong", "c.rs"),
        ("chieu cao", "c.rs"),
        ("ảnh", "c.rs"),
        ("thu phóng", "c.rs"),
        ("tỷ lệ", "c.rs"),
        ("thu phóng ảnh", "c.rs"),
        ("chieu rong va chieu cao", "c.rs"),
        ("tỉ lệ khung hình", "c.rs"),
    ] {
        let hits = search(&workspace.files, query, 5);
        assert_eq!(
            hits.first().map(|hit| hit.path.as_str()),
            Some(path),
            "{query}"
        );
    }
}

#[test]
fn con_trỏ_tìm_được_cả_vị_trí_nhập_và_địa_chỉ_bộ_nhớ() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", "fn hide_cursor() {}");
    write(root.path(), "b.rs", "fn raw_pointer() {}");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "con trỏ", 5);
    assert_eq!(hits.len(), 2);
}

fn title_search(auxiliary: &str, query: &str) -> Vec<String> {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/production.rs",
        "fn normalize_title(raw: &str) -> String { raw.trim().to_lowercase() }",
    );
    write(
        root.path(),
        auxiliary,
        r#"fn check_normalize_title() { normalize_title("A"); }"#,
    );
    let workspace = Workspace::scan(root.path()).unwrap();
    search(&workspace.files, query, 5)
        .into_iter()
        .map(|hit| hit.path)
        .collect()
}

#[test]
fn tìm_hành_vi_ưu_tiên_mã_nguồn_nhưng_vẫn_giữ_ca_thử_và_ví_dụ() {
    for auxiliary in [
        "tests/rules.rs",
        "src/rules/tests.rs",
        "src/rules_test.go",
        "src/rules.spec.ts",
        "src/test_rules.py",
        "examples/rules.rs",
        "benches/rules.rs",
    ] {
        assert_eq!(
            title_search(auxiliary, "normalize title"),
            ["src/production.rs", auxiliary]
        );
    }
}

#[test]
fn tìm_đích_danh_ca_thử_hoặc_ví_dụ_thì_không_hạ_điểm() {
    for (path, query) in [
        ("tests/rules.rs", "kiểm thử normalize title"),
        ("tests/rules.rs", "test normalize title"),
        ("examples/rules.rs", "ví dụ normalize title"),
        ("examples/rules.rs", "example normalize title"),
        ("benches/rules.rs", "benchmark normalize title"),
        ("src/contest.rs", "normalize title"),
    ] {
        assert_eq!(
            title_search(path, query),
            [path, "src/production.rs"],
            "{query}"
        );
    }
}

#[test]
fn tìm_tên_hàm_dài_ưu_tiên_đoạn_có_khai_báo_hơn_đuôi_ngắn() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "fn load_manifest() {{\n{}    flush();\n}}\n",
        body("chunk", 41)
    );
    write(root.path(), "src/parser.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "load_manifest")[0], (1, 40));
    assert_eq!(spans(&workspace, "flush")[0], (33, 44));
    assert_eq!(spans(&workspace, "load_manifest flush")[0], (33, 44));
    assert_eq!(spans(&workspace, "parser")[0], (33, 44));

    let short: String = (0..100).map(|n| format!("fn f{n}() {{}}\n")).collect();
    write(root.path(), "other.rs", &short);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "load_manifest")[0], (1, 40));
}

#[test]
fn tìm_tên_hàm_sau_chú_thích_dài_giữ_cửa_sổ_chứa_khai_báo() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "{}fn load_manifest() {{\n{}}}\n",
        "/// note note\n".repeat(40),
        body("chunk", 36)
    );
    write(root.path(), "src/parser.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "load_manifest")[0], (33, 72));
}

#[test]
fn hàm_phụ_trợ_trong_test_không_lấn_kiểu_dữ_liệu_khi_trùng_tên() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/lib.rs", "pub struct Version;");
    write(
        root.path(),
        "tests/util.rs",
        "fn version() -> Version { Version }",
    );
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "version", 5);
    assert_eq!(hits[0].path, "src/lib.rs");
    assert_eq!(hits[1].path, "tests/util.rs");
}

#[test]
fn truy_vấn_nhiều_từ_trùng_tiêu_đề_impl_không_được_tính_là_một_tên() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", "trait Read {}\nstruct Store;");
    write(root.path(), "b.rs", "impl Read for Store {}");
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "Read for Store", 5);
    assert_eq!(hits[0].score, hits[1].score);
    assert_eq!(hits[0].path, "a.rs");
}

#[test]
fn tìm_đúng_tên_hàm_chứa_dấu_tổ_hợp() {
    let root = TempDir::new().unwrap();
    let name = "cafe\u{301}";
    let text = format!("fn {name}() {{\n{}}}\n", body("chunk", 41));
    write(root.path(), "src/parser.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, name)[0], (1, 40));
}

#[test]
fn tìm_tên_hàm_tiếng_việt_khi_đuôi_chứa_từ_mở_rộng() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "fn tệp() {{\n{}    file();\n}}\n",
        "    chunk();\n".repeat(41)
    );
    write(root.path(), "src/parser.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    assert_eq!(spans(&workspace, "tệp")[0], (1, 40));
}

#[test]
fn tìm_cụm_từ_tiếng_việt_trong_tên_định_danh() {
    let root = TempDir::new().unwrap();
    for (path, name) in [
        ("a.rs", "polling_interval"),
        ("b.rs", "freeze_panes"),
        ("c.rs", "parse_formula"),
        ("d.rs", "config_override"),
        ("e.rs", "round_value"),
        ("f.rs", "draw_gauge"),
    ] {
        write(root.path(), path, &format!("fn {name}() {{}}"));
    }
    let workspace = Workspace::scan(root.path()).unwrap();
    for (query, path) in [
        ("chu kỳ", "a.rs"),
        ("cố định", "b.rs"),
        ("co dinh", "b.rs"),
        ("công thức", "c.rs"),
        ("ghi đè", "d.rs"),
        ("làm tròn", "e.rs"),
        ("thanh tiến độ", "f.rs"),
    ] {
        let hits = search(&workspace.files, query, 5);
        assert_eq!(
            hits.first().map(|hit| hit.path.as_str()),
            Some(path),
            "{query}"
        );
    }
    assert!(search(&workspace.files, "chu, kỳ", 5).is_empty());
}

#[test]
fn phân_biệt_chu_kỳ_và_chữ_ký_khi_có_dấu() {
    let root = TempDir::new().unwrap();
    write(root.path(), "a.rs", "fn polling_interval() {}");
    write(root.path(), "b.rs", "fn verify_signature() {}");
    let workspace = Workspace::scan(root.path()).unwrap();
    let paths = |query| {
        let mut paths = search(&workspace.files, query, 5)
            .into_iter()
            .map(|hit| hit.path)
            .collect::<Vec<_>>();
        paths.sort();
        paths
    };
    assert_eq!(paths("chữ ký"), ["b.rs"]);
    assert_eq!(paths("chu kỳ"), ["a.rs"]);
    assert_eq!(paths("chu ky"), ["a.rs", "b.rs"]);
}

#[test]
fn ngữ_cảnh_đếm_đoạn_vượt_giới_hạn_sau_khi_ưu_tiên_tệp() {
    let root = TempDir::new().unwrap();
    for path in ["a.rs", "b.rs", "c.rs"] {
        write(root.path(), path, "fn needle() {}");
    }
    write(root.path(), "other.rs", "fn other() {}");
    for (limit, paths, count) in [
        ("1", &[][..], 2),
        ("3", &[], 0),
        ("1", &["b.rs", "./b.rs"], 2),
        ("1", &["other.rs"], 3),
        ("2", &["other.rs", "b.rs"], 2),
    ] {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_flow-local"));
        command
            .args(["context", "needle", "--json", "--limit", limit, "--repo"])
            .arg(root.path())
            .arg("--harness")
            .arg(root.path().join("missing"));
        for path in paths {
            command.args(["--path", path]);
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["data"]["context"]["omitted"], serde_json::json!([]));
        let warnings: Vec<_> = result["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|warning| warning["code"] == "results_capped")
            .collect();
        if count == 0 {
            assert!(warnings.is_empty());
        } else {
            assert_eq!(warnings.len(), 1, "{limit} {paths:?}");
            assert_eq!(
                warnings[0]["message"],
                format!("Ranked excerpts beyond the context limit: {count}")
            );
        }
    }
}

#[test]
fn tìm_hành_vi_không_để_hai_ca_thử_cùng_tệp_đẩy_hàm_chính_ra_ngoài() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "fn normalize_title(raw: &str) -> String {{\n    let cleaned = raw.trim();\n    cleaned.to_lowercase()\n}}\n\n#[test]\nfn normalize_title_empty() {{ normalize_title(\"\"); }}\n\n#[test]\n#[should_panic]\nfn normalize_title_invalid() {{ normalize_title(\"?\"); }}\n\nfn other() {{\n{}}}\n",
        body("other", 35)
    );
    write(root.path(), "src/rules.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "normalize title", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].start_line, 1);
    assert!(hits[1].text.contains("#[test]"));
    for query in ["test normalize title", "kiểm thử normalize title"] {
        let hits = search(&workspace.files, query, 5);
        assert_eq!(hits.len(), 2);
        assert!(
            hits.iter().all(|hit| hit.text.contains("#[test]")),
            "{query}"
        );
    }
    assert_eq!(spans(&workspace, "normalize_title_invalid")[0], (9, 11));
}

#[test]
fn chỉ_ưu_tiên_khi_hai_ca_thử_cùng_gọi_trực_tiếp_một_hàm() {
    for second in [
        "",
        "#[test]\nfn normalize_title_other() { different(); }",
        "#[test]\nfn normalize_title_other() {\n    // { normalize_title();\n}",
        "#[test]\nfn normalize_titles() { normalize_title(); }",
        "fn normalize_title_other() { normalize_title(); }",
    ] {
        let root = TempDir::new().unwrap();
        let text = format!(
            "fn normalize_title() {{\n{}}}\n#[test]\nfn test_normalize_title() {{ normalize_title(); }}\n{second}\n",
            body("work", 42)
        );
        write(root.path(), "src/rules.rs", &text);
        let workspace = Workspace::scan(root.path()).unwrap();
        let hits = search(&workspace.files, "normalize title", 5);
        assert!(hits[0].start_line >= 45, "{second:?} {hits:?}");
    }
}

#[test]
fn đưa_hàm_đích_lên_vẫn_giữ_ca_thử_khớp_nhất_và_thứ_tự_điểm() {
    let root = TempDir::new().unwrap();
    let text = format!(
        "#[test]\nfn test_parse_record() {{\n    parse_record();\n}}\n#[test]\nfn parse_record_other() {{\n    setup();\n    parse_record();\n}}\nfn parse_record() {{\n{}}}\nfn unused() {{\n{}}}\n",
        body("work", 12),
        body("more", 24)
    );
    write(root.path(), "src/reader.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    let hits = search(&workspace.files, "parse record", 5);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].start_line, 10);
    assert_eq!(hits[1].start_line, 1);
    assert!(hits[0].score >= hits[1].score);
    assert_eq!(spans(&workspace, "parse_record_other")[0], (5, 9));
}

#[test]
fn đưa_hàm_có_tham_số_kiểu_lên_trước_hai_ca_thử() {
    for signature in [
        "fn parse_record<T: Read>(input: T) {",
        "fn parse_record<'a>(input: &'a str) {",
    ] {
        assert_eq!(
            first_line_for_parse_record(signature, ""),
            10,
            "{signature}"
        );
    }
}

#[test]
fn không_chọn_hàm_đích_khi_hàm_trùng_tên_có_tham_số_kiểu() {
    let duplicate = format!("fn parse_record<T>(input: T) {{\n{}}}\n", body("copy", 12));
    assert_eq!(
        first_line_for_parse_record("fn parse_record() {", &duplicate),
        1
    );
}

fn first_line_for_parse_record(signature: &str, extra: &str) -> usize {
    let root = TempDir::new().unwrap();
    let text = format!(
        "#[test]\nfn test_parse_record() {{\n    parse_record();\n}}\n#[test]\nfn parse_record_other() {{\n    setup();\n    parse_record();\n}}\n{signature}\n{}}}\n{extra}fn unused() {{\n{}}}\n",
        body("work", 12),
        body("more", 24)
    );
    write(root.path(), "src/reader.rs", &text);
    let workspace = Workspace::scan(root.path()).unwrap();
    search(&workspace.files, "parse record", 5)[0].start_line
}
