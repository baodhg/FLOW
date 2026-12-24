use flow_local::ask::{Draft, Status, verify};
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

fn draft(source: &str, start: usize, end: usize) -> Draft {
    serde_json::from_value(json!({
        "answered":true,"statements":[{"text":"A loan is renewed once.","evidence":[
            {"source":source,"start_line":start,"end_line":end}
        ]}]
    }))
    .unwrap()
}

#[test]
fn lấy_nguyên_văn_từ_khoảng_dòng_đã_đưa_cho_model() {
    let answer = verify(draft("src/loan.rs:10-13", 11, 12), &hits());
    let citation = &answer.statements[0].citations[0];
    assert_eq!((citation.start_line, citation.end_line), (11, 12));
    assert_eq!(citation.path, "src/loan.rs");
    assert_eq!(citation.quote, "    if loan.renewed {\n        return;");
}

#[test]
fn không_tự_sửa_khoảng_đảo_ngược_ngoài_nguồn_hay_chỉ_có_ngoặc() {
    for (source, start, end) in [
        ("ghost:10-13", 11, 11),
        ("src/loan.rs:10-13", 9, 11),
        ("src/loan.rs:10-13", 10, 14),
        ("src/loan.rs:10-13", 12, 11),
        ("src/loan.rs:10-13", 13, 13),
        ("src/loan.rs:10-13", 0, 0),
        ("src/loan.rs:10-13", 11, usize::MAX),
    ] {
        let answer = verify(draft(source, start, end), &hits());
        assert_eq!(answer.status, Status::Insufficient);
        assert_eq!(answer.unverified, ["A loan is renewed once."]);
    }
}

#[test]
fn giới_hạn_hai_mươi_bốn_dòng_kể_cả_dòng_trống_và_giữ_nguyên_khoảng_trắng() {
    let text = "alpha\n\n  {}\n  beta\n  gamma\n  delta";
    let hit = Hit {
        path: "x.rs".to_owned(),
        start_line: 1,
        end_line: 6,
        text: text.to_owned(),
        score: 1.0,
    };
    for (start, end) in [(2, 3), (2, 2)] {
        assert_eq!(
            verify(
                draft(&hit.location(), start, end),
                std::slice::from_ref(&hit)
            )
            .status,
            Status::Insufficient
        );
    }
    let answer = verify(draft(&hit.location(), 1, 5), &[hit]);
    assert_eq!(
        answer.statements[0].citations[0].quote,
        "alpha\n\n  {}\n  beta\n  gamma"
    );
}

#[test]
fn nội_dung_model_tự_chèn_không_thay_đổi_dòng_gốc() {
    let input: Draft = serde_json::from_value(
        json!({"answered":true,"statements":[{"text":"A loan","evidence":[{
            "source":"src/loan.rs:10-13","start_line":11,"end_line":11,"quote":"forged"
        }]}]}),
    )
    .unwrap();
    assert_eq!(
        verify(input, &hits()).statements[0].citations[0].quote,
        "    if loan.renewed {"
    );
}

#[test]
fn ý_có_bằng_chứng_được_giữ_ý_không_có_bị_tách_ra() {
    let mut draft = draft("README.md:1-1", 1, 1);
    draft.statements.push(
        serde_json::from_value(json!({ "text": "Fines are ten dollars.",
            "evidence": [{ "source": "README.md:1-1", "start_line":2,"end_line":2 }] }))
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
    let mut draft = draft("README.md:1-1", 1, 1);
    draft.statements[0].text = "Safe\u{1b}[2J text\u{7}".to_owned();
    let answer = verify(draft, &hits());
    assert_eq!(answer.statements[0].text, "Safe[2J text");
}

#[test]
fn câu_trả_lời_bị_cắt_ngang_là_lỗi_chứ_không_phải_thiếu_bằng_chứng() {
    let error = Draft::parse("{\"answered\": true, \"stat").unwrap_err();
    assert_eq!(error.code, ErrorCode::ModelFailed);
}

fn answer_from(lines: &str, route: &str) -> flow_local::ask::AskReport {
    let line = 20 + lines.lines().position(|line| line.trim() == route).unwrap();
    let hit = Hit {
        path: "src/fine.ts".to_owned(),
        start_line: 20,
        end_line: 19 + lines.lines().count(),
        score: 1.0,
        text: lines.to_owned(),
    };
    verify(draft(&hit.location(), line, line), &[hit])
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
    let answer = verify(draft("x.ts:2-3", 3, 3), &[long, short]);
    assert_eq!(answer.statements[0].citations.len(), 1);
}

#[test]
fn chỉ_sửa_nhãn_khi_đúng_một_đoạn_cùng_tệp_chứa_trọn_khoảng() {
    let mut shown = hits();
    let source = "src/loan.rs:10-13";
    let other = Hit {
        path: "src/loan.rs".to_owned(),
        start_line: 21,
        end_line: 22,
        score: 1.0,
        text: "first\nsecond".to_owned(),
    };
    shown.push(other.clone());
    let reply = verify(draft(source, 21, 22), &shown);
    assert_eq!(reply.status, Status::Answered);
    assert_eq!(reply.statements[0].citations[0].quote, "first\nsecond");
    for invalid in [
        draft(source, 20, 22),
        draft("README.md:1-1", 21, 22),
        draft("src/loan.rs:1-5", 21, 22),
    ] {
        assert_eq!(verify(invalid, &shown).status, Status::Insufficient);
    }
    shown.push(Hit {
        start_line: 20,
        text: "zero\nfirst\nsecond".to_owned(),
        ..other
    });
    assert_eq!(
        verify(draft(source, 21, 22), &shown).status,
        Status::Insufficient
    );
}
