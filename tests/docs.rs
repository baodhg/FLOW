use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn documents() -> Vec<(PathBuf, String)> {
    let mut pending = vec![root().join("docs")];
    let mut found: Vec<PathBuf> = fs::read_dir(root())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
        .collect();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found
        .into_iter()
        .filter_map(|path| fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

fn captures(pattern: &str, text: &str) -> Vec<String> {
    Regex::new(pattern)
        .unwrap()
        .captures_iter(text)
        .map(|found| found[1].to_owned())
        .collect()
}

fn registry() -> String {
    fs::read_to_string(root().join("docs/requirements/registry.yaml")).unwrap()
}

fn entries() -> Vec<String> {
    registry()
        .split("\n  - id: ")
        .skip(1)
        .map(str::to_owned)
        .collect()
}

#[test]
fn liên_kết_trong_tài_liệu_trỏ_tới_tệp_có_thật() {
    for (path, text) in documents() {
        for link in captures(r"\]\(([^)#\s]+)[^)]*\)", &text) {
            if !link.contains("://") {
                let target = path.parent().unwrap().join(&link);
                assert!(target.exists(), "{} -> {link}", path.display());
            }
        }
    }
}

#[test]
fn mã_req_và_adr_được_nhắc_tới_đều_tồn_tại() {
    let requirements: BTreeSet<String> = captures(r"(?m)^  - id: (REQ-\d{3})$", &registry())
        .into_iter()
        .collect();
    let decisions: BTreeSet<String> = fs::read_dir(root().join("docs/decisions"))
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.starts_with("ADR-").then(|| name[..8].to_owned())
        })
        .collect();
    assert_eq!(
        entries().len(),
        requirements.len(),
        "duplicate or malformed id"
    );
    for (path, text) in documents() {
        for id in captures(r"(REQ-\d{3})", &text) {
            assert!(requirements.contains(&id), "{} -> {id}", path.display());
        }
        for id in captures(r"(ADR-\d{4})", &text) {
            assert!(decisions.contains(&id), "{} -> {id}", path.display());
        }
    }
}

#[test]
fn mỗi_yêu_cầu_có_nguồn_trạng_thái_và_bằng_chứng_hợp_lệ() {
    for entry in entries() {
        let id = &entry[..7];
        for pattern in [
            r"(?m)^    title: (.+)$",
            r#"(?m)^    source: "(.+)"$"#,
            r"(?m)^    decision: (agreed|proposed|open)$",
            r"(?m)^    milestone: (M\d|later)$",
            r"(?m)^      - (.+)$",
        ] {
            assert!(!captures(pattern, &entry).is_empty(), "{id}: {pattern}");
        }
        let delivery = captures(r"(?m)^    delivery: (done|partial|planned)$", &entry);
        let evidence = captures(r"(?m)^    evidence: \[(.*)\]$", &entry);
        assert_eq!((delivery.len(), evidence.len()), (1, 1), "{id}");
        let files: Vec<&str> = evidence[0]
            .split(", ")
            .filter(|file| !file.is_empty())
            .collect();
        assert!(delivery[0] == "planned" || !files.is_empty(), "{id}");
        for file in files {
            assert!(root().join(file).exists(), "{id} -> {file}");
        }
    }
}

#[test]
fn sổ_quyết_định_liệt_kê_đủ_và_đúng_trạng_thái() {
    let index = fs::read_to_string(root().join("docs/decisions/README.md")).unwrap();
    for (path, text) in documents() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("ADR-") {
            let status = &captures(r"(?m)^- Trạng thái: (.+)$", &text)[0];
            let row = index.lines().find(|line| line.contains(&name));
            assert!(
                row.is_some_and(|row| row.contains(status.as_str())),
                "{name}"
            );
        }
    }
}

fn files_under(directory: &str) -> Vec<String> {
    let mut pending = vec![root().join(directory)];
    let mut found = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root()).unwrap().to_string_lossy();
            if path.is_dir() {
                pending.push(path);
            } else if !relative.ends_with(".DS_Store") {
                found.push(relative.replace('\\', "/"));
            }
        }
    }
    found
}

#[test]
fn cây_thư_mục_liệt_kê_đủ_tệp_và_không_có_tệp_ma() {
    let structure = fs::read_to_string(root().join("docs/architecture/structure.md")).unwrap();
    let listed: BTreeSet<String> = captures(r"(?m)^\| `([^`]+)` \|", &structure)
        .into_iter()
        .collect();
    for directory in ["src", "tests", "docs", ".github"] {
        for file in files_under(directory) {
            let is_decision = file.starts_with("docs/decisions/ADR-");
            assert!(is_decision || listed.contains(&file), "missing {file}");
        }
    }
    for path in listed.iter().filter(|path| !path.contains('*')) {
        assert!(root().join(path).exists(), "no such file {path}");
    }
}

#[test]
fn từ_điển_có_đủ_mọi_trường_được_xuất_ra_json() {
    let dictionary = fs::read_to_string(root().join("docs/product/dictionary.md")).unwrap();
    let listed: BTreeSet<String> = captures(r"(?m)^\| `(\w+\.\w+)` \|", &dictionary)
        .into_iter()
        .collect();
    let structs =
        Regex::new(
            r"derive\([^)]*\bSerialize\b[^)]*\)\]\s*(?:#\[[^\]]*\]\s*)*pub struct (\w+)(?:<\w+>)? \{([^}]*)\}",
        )
        .unwrap();
    let mut exported = BTreeSet::new();
    for file in files_under("src") {
        let source = fs::read_to_string(root().join(file)).unwrap();
        for found in structs.captures_iter(&source) {
            for field in captures(r"pub (\w+):", &found[2]) {
                exported.insert(format!("{}.{field}", &found[1]));
            }
        }
    }
    assert!(exported.contains("Hit.path"), "no exported field was found");
    assert_eq!(listed, exported);
}
