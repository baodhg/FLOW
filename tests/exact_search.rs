use flow_local::exact_search::{ExactMatcher, ExactOptions, exact_search};
use flow_local::workspace::{SkipReason, SourceFile, Workspace};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn file(text: &str) -> SourceFile {
    SourceFile {
        path: "src/a.rs".to_owned(),
        lines: text.lines().map(str::to_owned).collect(),
    }
}

#[test]
fn nhiều_chỗ_khớp_trên_một_dòng_trả_vị_trí_ký_tự() {
    let found = exact_search(&[file("été été")], "é", ExactOptions::default(), 20).unwrap();
    assert_eq!(found.hits.len(), 3);
    assert_eq!(
        (found.hits[0].start_column, found.hits[0].end_column),
        (1, 2)
    );
    assert_eq!(
        (found.hits[1].start_column, found.hits[1].end_column),
        (3, 4)
    );
    assert_eq!(
        (found.hits[2].start_column, found.hits[2].end_column),
        (5, 6)
    );
}

#[test]
fn bộ_tìm_dùng_lại_trả_hit_đúng_cho_từng_tệp() {
    let matcher = ExactMatcher::new("needle", ExactOptions::default()).unwrap();
    let found = matcher.search_file(&file("needle needle"), 10).unwrap();
    assert_eq!(found.hits.len(), 2);
    assert_eq!(found.hits[0].path, "src/a.rs");
}

#[test]
fn nguyên_từ_và_regex_sai_được_xử_lý_rõ() {
    let files = [file("cat concatenate")];
    let found = exact_search(
        &files,
        "cat",
        ExactOptions {
            whole_word: true,
            ..ExactOptions::default()
        },
        20,
    )
    .unwrap();
    assert_eq!(found.hits.len(), 1);
    let error = exact_search(
        &files,
        "[",
        ExactOptions {
            regex: true,
            ..ExactOptions::default()
        },
        20,
    )
    .unwrap_err();
    assert!(error.to_string().contains("position"));
}

#[test]
fn regex_neo_dòng_khớp_mỗi_dòng_trong_tệp() {
    let found = exact_search(
        &[file("fn one\nfn two")],
        "^fn",
        ExactOptions {
            case_sensitive: true,
            regex: true,
            ..ExactOptions::default()
        },
        20,
    )
    .unwrap();
    assert_eq!(found.hits.len(), 2);
    assert_eq!(
        found
            .hits
            .iter()
            .map(|hit| hit.start_line)
            .collect::<Vec<_>>(),
        [1, 2]
    );
}

#[test]
fn khớp_chạm_xuống_dòng_được_cắt_và_khớp_nhiều_dòng_giữ_dải_dòng() {
    let found = exact_search(
        &[file("foo\na\nb")],
        "foo\\s|a\\nb",
        ExactOptions {
            case_sensitive: true,
            regex: true,
            ..ExactOptions::default()
        },
        20,
    )
    .unwrap();
    assert_eq!(found.hits.len(), 2);
    assert_eq!(
        (
            found.hits[0].start_line,
            found.hits[0].end_line,
            found.hits[0].start_column,
            found.hits[0].end_column,
        ),
        (1, 1, 1, 4)
    );
    assert_eq!(
        (
            found.hits[1].start_line,
            found.hits[1].end_line,
            found.hits[1].start_column,
            found.hits[1].end_column,
        ),
        (2, 3, 1, 2)
    );
}

#[test]
fn nguyên_từ_tiếng_việt_vẫn_tìm_được_khớp_chồng_lên_khớp_bị_loại() {
    let found = exact_search(
        &[file("đàlạt đà")],
        "(?:à|đà)",
        ExactOptions {
            case_sensitive: true,
            whole_word: true,
            regex: true,
        },
        20,
    )
    .unwrap();
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits[0].start_column, 7);
    assert_eq!(found.hits[0].end_column, 9);
}

#[test]
fn phân_biệt_hoa_thường_và_giới_hạn_kết_quả() {
    let found = exact_search(
        &[file("A a a")],
        "a",
        ExactOptions {
            case_sensitive: true,
            ..ExactOptions::default()
        },
        2,
    )
    .unwrap();
    assert_eq!(found.hits.len(), 2);
    assert_eq!(found.capped, 0);
}

fn write(root: &Path, path: &str, content: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

#[test]
fn mỗi_repo_tôn_trọng_gitignore_và_dòng_bí_mật_không_khớp() {
    let root = TempDir::new().unwrap();
    write(root.path(), "one/.gitignore", "hidden.rs\n");
    write(root.path(), "two/.gitignore", "private.rs\n");
    write(root.path(), "one/hidden.rs", "needle\n");
    write(root.path(), "two/private.rs", "needle\n");
    write(
        root.path(),
        "one/open.rs",
        "needle\napiKey = \"abcdefghijklmnopqrst\"\n",
    );
    let workspace = Workspace::scan(root.path()).unwrap();
    let found = exact_search(&workspace.files, "needle", ExactOptions::default(), 20).unwrap();
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits[0].path, "one/open.rs");
    assert_eq!(workspace.redacted_lines, 1);
}

#[test]
fn trang_kết_quả_dùng_con_trỏ_của_page() {
    let files = [file("a a a")];
    let first = flow_local::exact_search::exact_search_page(
        &files,
        "a",
        ExactOptions {
            case_sensitive: true,
            ..ExactOptions::default()
        },
        2,
        None,
    )
    .unwrap();
    let cursor = first.page.unwrap().next_cursor.unwrap();
    let second = flow_local::exact_search::exact_search_page(
        &files,
        "a",
        ExactOptions {
            case_sensitive: true,
            ..ExactOptions::default()
        },
        2,
        Some(&cursor),
    )
    .unwrap();
    assert_eq!(second.hits.len(), 1);
    assert_eq!(second.page.unwrap().total, 3);
}

#[test]
fn exact_scan_chỉ_che_dòng_bí_mật_khi_dòng_đó_khớp() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/a.rs",
        "apiKey = \"abcdefghijklmnopqrst\"\nneedle\n",
    );
    let workspace = Workspace::scan_exact(root.path()).unwrap();
    assert_eq!(workspace.redacted_lines, 0);
    let found = exact_search(
        &workspace.files,
        "abcdefghijklmnopqrst",
        ExactOptions::default(),
        10,
    )
    .unwrap();
    assert!(found.hits.is_empty());
    assert_eq!(found.redacted_lines, 1);
}

#[test]
fn tìm_mã_che_toàn_bộ_thân_khóa_nhiều_dòng_trước_khi_trả_kết_quả() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/key.ts",
        "-----BEGIN PRIVATE KEY-----\nMIIEfirst\nMIIEsecond\n-----END PRIVATE KEY-----\n",
    );
    let workspace = Workspace::scan_exact(root.path()).unwrap();
    let found = exact_search(&workspace.files, "MIIE", ExactOptions::default(), 10).unwrap();
    assert!(found.hits.is_empty());
    assert_eq!(found.redacted_lines, 4);
}

#[test]
fn tìm_mã_che_dòng_trống_nằm_trong_khóa_nhiều_dòng() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/key.ts",
        "-----BEGIN PRIVATE KEY-----\nMIIEfirst\n\n-----END PRIVATE KEY-----\n",
    );
    let workspace = Workspace::scan_exact(root.path()).unwrap();
    let found = exact_search(&workspace.files, "MIIE", ExactOptions::default(), 10).unwrap();
    assert!(found.hits.is_empty());
    assert_eq!(found.redacted_lines, 4);
}

#[test]
fn tìm_dòng_begin_che_và_đếm_toàn_bộ_khóa() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/key.ts",
        "-----BEGIN PRIVATE KEY-----\nMIIEbody\n-----END PRIVATE KEY-----\n",
    );
    let workspace = Workspace::scan_exact(root.path()).unwrap();
    let found = exact_search(
        &workspace.files,
        "BEGIN PRIVATE KEY",
        ExactOptions::default(),
        10,
    )
    .unwrap();
    assert!(found.hits.is_empty());
    assert_eq!(found.redacted_lines, 3);
}

#[test]
fn dòng_bí_mật_nhiều_chỗ_khớp_chỉ_đếm_một_lần() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/a.rs",
        "apiKey = \"abcdefghijklmnopqrst\"; apiKey = \"abcdefghijklmnopqrst\"\n",
    );
    let workspace = Workspace::scan_exact(root.path()).unwrap();
    let found = exact_search(&workspace.files, "apiKey", ExactOptions::default(), 10).unwrap();
    assert!(found.hits.is_empty());
    assert_eq!(found.redacted_lines, 1);
}

#[test]
fn đếm_dòng_bị_che_được_đánh_dấu_cận_dưới_khi_dừng_sớm() {
    let files = [
        SourceFile {
            path: "a.rs".to_owned(),
            lines: vec!["needle needle needle".to_owned()],
        },
        SourceFile {
            path: "b.rs".to_owned(),
            lines: vec!["needle apiKey = \"abcdefghijklmnopqrst\"".to_owned()],
        },
    ];
    let early = flow_local::exact_search::exact_search_page(
        &files,
        "needle",
        ExactOptions::default(),
        1,
        None,
    )
    .unwrap();
    let complete = exact_search(&files, "needle", ExactOptions::default(), 10).unwrap();
    assert_eq!(early.redacted_lines, 0);
    assert!(!early.redacted_lines_exact);
    assert_eq!(complete.redacted_lines, 1);
    assert!(complete.redacted_lines_exact);
}

#[test]
fn trang_som_bao_tong_la_uoc_tinh_va_con_trang() {
    let files = [file("needle needle needle needle needle")];
    let found = flow_local::exact_search::exact_search_page(
        &files,
        "needle",
        ExactOptions::default(),
        2,
        None,
    )
    .unwrap();
    let page = found.page.unwrap();
    assert_eq!(found.hits.len(), 2);
    assert_eq!(page.total, 3);
    assert!(!page.total_exact);
    assert!(page.has_more);
}

#[test]
fn dừng_sớm_không_làm_thay_đổi_bộ_đếm_tệp_bị_bỏ_qua() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/a.rs", "needle needle needle\n");
    write(root.path(), "src/binary.bin", "\0binary");
    write(root.path(), "deploy/prod.env", "KEY=value\n");
    write(root.path(), "src/large.rs", &"x".repeat(512 * 1024 + 1));

    let early_workspace = Workspace::scan_exact(root.path()).unwrap();
    let early = flow_local::exact_search::exact_search_page(
        &early_workspace.files,
        "needle",
        ExactOptions::default(),
        1,
        None,
    )
    .unwrap();
    assert!(!early.page.unwrap().total_exact);

    let complete_workspace = Workspace::scan_exact(root.path()).unwrap();
    let complete = exact_search(
        &complete_workspace.files,
        "needle",
        ExactOptions::default(),
        10,
    )
    .unwrap();
    assert_eq!(complete.total, 3);
    assert_eq!(early_workspace.skipped, complete_workspace.skipped);
    assert!(early_workspace.skipped.contains_key(&SkipReason::NotText));
    assert!(
        early_workspace
            .skipped
            .contains_key(&SkipReason::SecretPath)
    );
    assert!(early_workspace.skipped.contains_key(&SkipReason::TooLarge));
}
