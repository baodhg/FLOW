use flow_local::context::{assemble, assemble_prioritized};
use flow_local::harness::{Brief, Harness, Rule};
use flow_local::search::Hit;

fn rule(id: &str, severity: &str, gist: &str) -> Rule {
    Rule {
        id: id.to_owned(),
        severity: severity.to_owned(),
        title: format!("title {id}"),
        gist: gist.to_owned(),
        file: format!("{id}.md"),
    }
}

fn ready(rules: Vec<Rule>) -> Harness {
    Harness::Ready {
        version: "1.7.1".to_owned(),
        brief: Brief {
            rules,
            memory: vec![],
            plans: vec![],
        },
    }
}

fn hit(path: &str, lines: usize) -> Hit {
    Hit {
        path: path.to_owned(),
        start_line: 33,
        end_line: 32 + lines,
        score: 1.0,
        text: vec!["let value = 1;"; lines].join("\n"),
    }
}

#[test]
fn luật_critical_đứng_trước_và_mã_có_số_dòng_thật() {
    let harness = ready(vec![rule("low", "low", ""), rule("must", "critical", "")]);
    let pack = assemble("task", &harness, &[hit("a.rs", 2)], 1_000).unwrap();
    assert_eq!(pack.included, ["rule must", "rule low", "code a.rs:33-34"]);
    assert!(pack.text.contains("   34 | let value = 1;"));
}

#[test]
fn không_bao_giờ_vượt_ngân_sách_và_nêu_phần_bị_bỏ() {
    let hits = [hit("big.rs", 40), hit("small.rs", 1)];
    let pack = assemble("task", &Harness::Missing, &hits, 120).unwrap();
    assert!(pack.used_tokens <= 120);
    assert_eq!(pack.included, ["code small.rs:33-33"]);
    assert_eq!(pack.omitted, ["code big.rs:33-72"]);
}

#[test]
fn thiếu_chỗ_cho_luật_critical_thì_báo_lỗi_chứ_không_bỏ_lặng_lẽ() {
    let harness = ready(vec![rule("must", "critical", &"x".repeat(900))]);
    let error = assemble("task", &harness, &[], 100).unwrap_err();
    assert!(error.to_string().contains("rule must"));
}

#[test]
fn ghép_trực_tiếp_cũng_che_bí_mật_của_luật_trước_khi_tính_ngân_sách() {
    let fake = "q".repeat(18);
    let harness = ready(vec![rule(
        "r",
        "critical",
        &format!("keep\nexport DB_PASSWORD={fake}"),
    )]);
    let pack = assemble("task", &harness, &[], 500).unwrap();
    assert!(pack.text.contains("keep\nexport DB_PASSWORD=[redacted]"));
    assert!(!pack.text.contains(&fake));
}

#[test]
fn giữ_văn_bản_luật_và_chỉ_che_giá_trị_nhạy_cảm() {
    let safe = "Token: refreshToken phải xoay vòng mỗi lần dùng\nPassword: bcrypt.hash() trước khi lưu, cấm so sánh chuỗi\nToken: idempotency bắt buộc cho mọi lệnh trả tiền\nĐặt max_tokens=1024 khi gọi model";
    let sensitive = "Chạy `API_KEY=FAKEVALUE1234 ./run`\nStaging dùng password: FAKEVALUE1234\n- **Password**: FAKEVALUE1234\nĐăng nhập (password=FAKEVALUE1234)\nMật khẩu: FAKEVALUE1234\nexport TOKEN=FAKEVALUE1234 SECRET=FAKEVALUE1234";
    let mut harness = ready(vec![rule("r", "critical", &format!("{safe}\n{sensitive}"))]);
    assert_eq!(harness.redact(), 6);
    assert_eq!(harness.redact(), 0);
    let pack = assemble("task", &harness, &[], 1000).unwrap();
    assert!(pack.text.contains(safe));
    assert!(
        pack.text
            .contains(&sensitive.replace("FAKEVALUE1234", "[redacted]"))
    );
}

#[test]
fn tệp_chỉ_định_sau_luật_bắt_buộc_và_trước_luật_tùy_chọn() {
    let required = rule("must", "critical", "keep");
    let hits = [hit("chosen.rs", 1), hit("other.rs", 1)];
    let budget = assemble("task", &ready(vec![required.clone()]), &hits[..1], 1000)
        .unwrap()
        .used_tokens;
    let harness = ready(vec![rule("low", "low", "optional"), required]);
    let pack = assemble_prioritized("task", &harness, &hits, 1, budget).unwrap();
    assert_eq!(pack.included, ["rule must", "code chosen.rs:33-33"]);
    assert_eq!(pack.omitted, ["rule low", "code other.rs:33-33"]);
    assert_eq!(pack.used_tokens, budget);
}

#[test]
fn hai_tệp_chỉ_định_sát_ngân_sách_sau_luật_bắt_buộc() {
    let harness = ready(vec![rule(
        "must",
        "critical",
        &"keep this rule ".repeat(60),
    )]);
    let hits = [hit("first.rs", 40), hit("second.rs", 40)];
    let cost = |count| {
        assemble("task", &harness, &hits[..count], 4000)
            .unwrap()
            .used_tokens
    };
    let budget = cost(2);
    let pack = assemble_prioritized("task", &harness, &hits, 2, budget).unwrap();
    assert_eq!(
        pack.included,
        ["rule must", "code first.rs:33-72", "code second.rs:33-72"]
    );
    assert!(pack.omitted.is_empty());
    assert_eq!(pack.used_tokens, budget);

    let short = assemble_prioritized("task", &harness, &hits, 2, budget - 1).unwrap();
    assert_eq!(short.included, ["rule must", "code first.rs:33-72"]);
    assert_eq!(short.omitted, ["code second.rs:33-72"]);
    assert_eq!(short.used_tokens, cost(1));
    assert!(!short.text.contains("second.rs"));

    let error = assemble_prioritized("task", &harness, &hits, 2, cost(0) - 1).unwrap_err();
    assert!(error.to_string().contains("rule must"));
}
