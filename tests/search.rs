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
    write(repo.path(), ".cache/x/y.rs", "fn hidden() {}");
    write(repo.path(), "build/z.rs", "fn built() {}");
    write(repo.path(), ".git/config", "internal");
    let workspace = Workspace::scan(repo.path()).unwrap();
    assert_eq!(paths(&workspace), ["a.rs"]);
    assert_eq!(workspace.skipped[&SkipReason::Hidden], 2);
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
    let sensitive = r#"cd /app&&DB_PASSWORD=FAKEVALUE1234 ./run
(DB_PASSWORD=FAKEVALUE1234 ./run)
docker run -e "DB_PASSWORD=FAKEVALUE1234" img
export "DB_PASSWORD=FAKEVALUE1234"
sh -c 'DB_PASSWORD=FAKEVALUE1234 ./run'
mysql --password=FAKEVALUE1234
DB_PASSWORD=${DB_PASSWORD:-FAKEVALUE1234}
TOKEN="${TOKEN:-FAKEVALUE1234}"
export DB_TOKEN='$FAKEVALUE1234'
DB_PASSWORD=$'FAKEVALUE1234'
DB_PASSWORD+=FAKEVALUE1234
DB_PASSWORD=$PREFIX-FAKEVALUE1234
cat <<END
password: FAKEVALUE1234
password = FAKEVALUE1234
END"#;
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
    assert!(!lines.join("\n").contains("FAKEVALUE1234"));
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
