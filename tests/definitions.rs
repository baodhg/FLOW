use flow_local::definitions::with_definitions;
use flow_local::search::Hit;
use flow_local::workspace::SourceFile;

fn file(path: &str, text: &str) -> SourceFile {
    SourceFile {
        path: path.to_owned(),
        lines: text.lines().map(str::to_owned).collect(),
    }
}

fn hit(path: &str, line: usize, text: &str) -> Hit {
    Hit {
        path: path.to_owned(),
        start_line: line,
        end_line: line,
        score: 1.0,
        text: text.to_owned(),
    }
}

fn found(files: &[SourceFile], hits: Vec<Hit>) -> Vec<String> {
    with_definitions(files, hits)
        .iter()
        .map(Hit::location)
        .collect()
}

#[test]
fn hằng_số_được_nhắc_kèm_dòng_định_nghĩa_ngay_sau_đoạn_dùng_nó() {
    let files = [file(
        "loan.rs",
        "const OLD_MAX_DAYS: u32 = 7;\nconst MAX_DAYS: u32 = 14;\n\nfn late(days: u32) -> bool { days > MAX_DAYS }",
    )];
    let hits = vec![
        hit(
            "loan.rs",
            4,
            "fn late(days: u32) -> bool { days > MAX_DAYS }",
        ),
        hit("README.md", 1, "MAX_DAYS limits a loan."),
    ];
    assert_eq!(
        found(&files, hits),
        ["loan.rs:4-4", "loan.rs:2-2", "README.md:1-1"]
    );
}

#[test]
fn tìm_sang_tệp_khác_chỉ_khi_định_nghĩa_là_duy_nhất() {
    let used = || vec![hit("late.js", 1, "if (days > MAX_DAYS) fine();")];
    let one = [
        file("late.js", "if (days > MAX_DAYS) fine();"),
        file("a.js", "export const MAX_DAYS = 14;"),
    ];
    assert_eq!(found(&one, used()), ["late.js:1-1", "a.js:1-1"]);
    let two = [
        file("a.js", "export const MAX_DAYS = 14;"),
        file("b.js", "export const MAX_DAYS = 30;"),
    ];
    assert_eq!(found(&two, used()), ["late.js:1-1"]);
}

#[test]
fn định_nghĩa_nhiều_dòng_được_lấy_đủ_còn_phép_so_sánh_thì_không() {
    let files = [file(
        "kinds.py",
        "if x == LOAN_KINDS:\n    pass\nLOAN_KINDS = [\n    'book',\n];\n",
    )];
    assert_eq!(
        found(&files, vec![hit("use.py", 1, "for kind in LOAN_KINDS:")]),
        ["use.py:1-1", "kinds.py:3-5"]
    );
}

#[test]
fn các_định_nghĩa_nằm_sát_nhau_được_gộp_thành_một_đoạn() {
    let files = [file(
        "loan.rs",
        "const MAX_DAYS: u32 = 14;\nconst MAX_LOANS: u32 = 3;\n\nconst MAX_FINE: u32 = 9;",
    )];
    let used = vec![hit("use.rs", 1, "MAX_LOANS + MAX_FINE + MAX_DAYS")];
    let shown = with_definitions(&files, used);
    let places: Vec<String> = shown.iter().map(Hit::location).collect();
    assert_eq!(places, ["use.rs:1-1", "loan.rs:1-2", "loan.rs:4-4"]);
    assert_eq!(
        shown[1].text,
        "const MAX_DAYS: u32 = 14;\nconst MAX_LOANS: u32 = 3;"
    );
}
