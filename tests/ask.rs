use flow_local::ask::{Draft, MAX_QUOTE_CHARS, Status, verify};
use flow_local::error::ErrorCode;
use flow_local::search::Hit;
use serde_json::json;

fn hits() -> Vec<Hit> {
    vec![
        Hit {
            path: "src/loan.rs".to_owned(),
            start_line: 10,
            end_line: 13,
            score: 1.0,
            text: "fn renew(loan: &mut Loan) {\n    if loan.renewed {\n        return;\n    }"
                .to_owned(),
        },
        Hit {
            path: "README.md".to_owned(),
            start_line: 1,
            end_line: 1,
            score: 0.5,
            text: "A loan can be renewed once.".to_owned(),
        },
    ]
}

fn draft(source: &str, quote: &str) -> Draft {
    serde_json::from_value(json!({
        "answered": true,
        "statements": [{ "text": "A loan is renewed once.",
            "evidence": [{ "source": source, "quote": quote }] }]
    }))
    .unwrap()
}

#[test]
fn trích_dẫn_nhận_số_dòng_thật_từ_câu_được_chép() {
    let answer = verify(draft("src/loan.rs:10-13", "if loan.renewed {"), &hits());
    let citation = &answer.statements[0].citations[0];
    assert_eq!(answer.status, Status::Answered);
    assert_eq!(citation.path, "src/loan.rs");
    assert_eq!((citation.start_line, citation.end_line), (11, 11));
    assert_eq!(citation.quote, "    if loan.renewed {");
}

#[test]
fn chép_nhiều_dòng_hoặc_kèm_số_dòng_vẫn_nhận_đúng_chỗ() {
    let quote = "   11 | if loan.renewed {\n   12 |   return;";
    let answer = verify(draft("src/loan.rs:10-13", quote), &hits());
    let citation = &answer.statements[0].citations[0];
    assert_eq!((citation.start_line, citation.end_line), (11, 12));
}

#[test]
fn câu_bịa_hoặc_sai_nguồn_không_được_coi_là_bằng_chứng() {
    for (source, quote) in [
        ("src/loan.rs:10-13", "if loan.is_overdue() {"),
        ("README.md:1-1", "if loan.renewed {"),
        ("src/ghost.rs:1-9", "if loan.renewed {"),
        ("src/loan.rs:10-13", "}"),
        ("src/loan.rs:10-13", "loan"),
        ("src/loan.rs:10-13", "loan.renewed"),
        ("src/loan.rs:10-13", "if loan.renewed { panic!(); }"),
        ("README.md:1-1", "loan cannot be renewed once."),
        ("src/loan.rs:10-13", ""),
    ] {
        let answer = verify(draft(source, quote), &hits());
        assert_eq!(answer.status, Status::Insufficient, "{source} {quote}");
        assert!(answer.statements.is_empty());
        assert_eq!(answer.unverified, ["A loan is renewed once."]);
    }
}

#[test]
fn ý_có_bằng_chứng_được_giữ_ý_không_có_bị_tách_ra() {
    let mut draft = draft("README.md:1-1", "A loan can be renewed once.");
    draft.statements.push(
        serde_json::from_value(json!({ "text": "Fines are ten dollars.",
            "evidence": [{ "source": "README.md:1-1", "quote": "Fines are ten dollars." }] }))
        .unwrap(),
    );
    let answer = verify(draft, &hits());
    assert_eq!(answer.status, Status::Answered);
    assert_eq!(answer.statements.len(), 1);
    assert_eq!(answer.unverified, ["Fines are ten dollars."]);
}

#[test]
fn model_nói_không_đủ_bằng_chứng_thì_giữ_nguyên() {
    let draft: Draft =
        serde_json::from_value(json!({ "answered": false, "statements": [] })).unwrap();
    assert_eq!(verify(draft, &hits()).status, Status::Insufficient);
}

#[test]
fn câu_trả_lời_không_mang_mã_điều_khiển_terminal() {
    let mut draft = draft("README.md:1-1", "A loan can be renewed once.");
    draft.statements[0].text = "Safe\u{1b}[2J text\u{7}".to_owned();
    let answer = verify(draft, &hits());
    assert_eq!(answer.statements[0].text, "Safe[2J text");
}

#[test]
fn câu_trả_lời_bị_cắt_ngang_là_lỗi_chứ_không_phải_thiếu_bằng_chứng() {
    let error = Draft::parse("{\"answered\": true, \"stat").unwrap_err();
    assert_eq!(error.code, ErrorCode::ModelFailed);
}

fn answer_from(lines: &str, quote: &str) -> flow_local::ask::AskReport {
    let hit = Hit {
        path: "src/fine.rs".to_owned(),
        start_line: 20,
        end_line: 19 + lines.lines().count(),
        score: 1.0,
        text: lines.to_owned(),
    };
    verify(draft(&hit.location(), quote), &[hit])
}

#[test]
fn câu_bị_ngắt_dòng_trong_chú_thích_vẫn_tìm_được_đủ_các_dòng() {
    let lines = "/// Fines are capped at\n/// ten dollars per loan.\nconst CAP: u32 = 10;";
    for quote in [
        "Fines are capped at ten dollars per loan.",
        "/// Fines are capped at\n/// ten dollars per loan.",
        "capped at ten dollars per loan",
    ] {
        let answer = answer_from(lines, quote);
        let citation = &answer.statements[0].citations[0];
        assert_eq!((citation.start_line, citation.end_line), (20, 21));
        assert_eq!(
            citation.quote,
            "/// Fines are capped at\n/// ten dollars per loan."
        );
    }
}

#[test]
fn dòng_trống_ở_giữa_không_làm_mất_trích_dẫn() {
    let answer = answer_from(
        "let a = open();\n\nlet b = close(a);",
        "let a = open();\nlet b = close(a);",
    );
    let citation = &answer.statements[0].citations[0];
    assert_eq!((citation.start_line, citation.end_line), (20, 22));
}

#[test]
fn câu_lặp_ở_nhiều_chỗ_không_đủ_để_chỉ_đúng_dòng() {
    let lines = "if late {\n    return Err(Refused);\n}\nif lost {\n    return Err(Refused);\n}";
    let ambiguous = answer_from(lines, "return Err(Refused);");
    assert_eq!(ambiguous.status, Status::Insufficient);
    let distinct = answer_from(lines, "if lost {\n    return Err(Refused);");
    assert_eq!(distinct.statements[0].citations[0].start_line, 23);
}

#[test]
fn dấu_phủ_định_bị_bỏ_mất_thì_không_khớp() {
    let answer = answer_from(
        "if !loan.renewed && loan.open {",
        "loan.renewed && loan.open {",
    );
    assert_eq!(answer.status, Status::Insufficient);
}

#[test]
fn câu_trích_dài_bị_cắt_ở_giới_hạn_vẫn_khớp_phần_đã_chép() {
    let line = "word ".repeat(100);
    let quote: String = format!("start {line}")
        .chars()
        .take(MAX_QUOTE_CHARS)
        .collect();
    let answer = answer_from(&format!("start {line}"), &quote);
    assert_eq!(answer.status, Status::Answered);
}

#[test]
fn khoảng_dòng_chỉ_bổ_sung_ngữ_cảnh_khi_chứa_câu_trích_thật() {
    let checked = |start: usize, end: usize, quote: &str| {
        let draft = serde_json::from_value(json!({
            "answered":true,"statements":[{"text":"Refused","evidence":[{
                "source":"src/loan.rs:10-13","start_line":start,"end_line":end,"quote":quote
            }]}]
        }))
        .unwrap();
        verify(draft, &hits())
    };
    let quote = "if loan.renewed {";
    let answer = checked(11, 12, quote);
    let citation = &answer.statements[0].citations[0];
    assert_eq!(citation.quote, "    if loan.renewed {\n        return;");
    assert_eq!((citation.start_line, citation.end_line), (11, 12));
    for (start, end) in [(0, 11), (11, 99), (12, 12), (12, 11), (0, usize::MAX)] {
        let answer = checked(start, end, quote);
        let citation = &answer.statements[0].citations[0];
        assert_eq!((citation.start_line, citation.end_line), (11, 11));
    }
    assert_eq!(
        checked(11, 12, "if loan.closed {").status,
        Status::Insufficient
    );
}

#[test]
fn trích_tuyến_http_kèm_tiền_tố_duy_nhất_trong_đoạn_đã_đọc() {
    let answer = answer_from(
        "@Controller('books')\nclass Books {\n  @Post('renew')\n  renew() {}\n}",
        "@Post('renew')",
    );
    let cites = &answer.statements[0].citations;
    assert_eq!(cites.len(), 2);
    assert_eq!(cites[1].quote, "@Controller('books')");
    assert_eq!(cites[1].start_line, 20);
    let ambiguous = answer_from(
        "@Controller('a')\n@Controller('b')\n@Get('all')",
        "@Get('all')",
    );
    assert_eq!(ambiguous.statements[0].citations.len(), 1);
}

#[test]
fn không_gắn_tiền_tố_trùng_phía_sau_hoặc_của_lớp_đã_đóng() {
    for source in [
        "@Controller('a')\n@Get('all')\n@Controller('a')",
        "  @Controller('old')\n  class Old {\n  }\n  class New {\n    @Get('all')",
    ] {
        let answer = answer_from(source, "@Get('all')");
        assert_eq!(answer.statements[0].citations.len(), 1);
    }
}

#[test]
fn chỉ_lấy_tiền_tố_trong_đoạn_được_dẫn_khi_hai_đoạn_chồng_lên_nhau() {
    let excerpt = |start_line, text: &str| Hit {
        path: "x.ts".to_owned(),
        start_line,
        end_line: 3,
        score: 1.0,
        text: text.to_owned(),
    };
    let long = excerpt(1, "@Controller('books')\nclass Books {\n  @Get('all')");
    let short = excerpt(2, "class Books {\n  @Get('all')");
    let answer = verify(draft("x.ts:2-3", "@Get('all')"), &[long, short]);
    assert_eq!(answer.statements[0].citations.len(), 1);
}
