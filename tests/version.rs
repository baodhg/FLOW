use std::fs;

use serde_json::Value;

#[test]
fn mọi_crate_dùng_chung_phiên_bản_workspace() {
    let root = fs::read_to_string("Cargo.toml").unwrap();
    assert!(root.contains(&format!(
        "[workspace.package]\nversion = \"{}\"",
        env!("CARGO_PKG_VERSION")
    )));
    for path in [
        "Cargo.toml",
        "desk/Cargo.toml",
        "terminal/Cargo.toml",
        "quit/Cargo.toml",
    ] {
        let manifest = fs::read_to_string(path).unwrap();
        let package = manifest
            .split("[package]")
            .nth(1)
            .unwrap()
            .split('[')
            .next()
            .unwrap();
        assert!(
            package
                .lines()
                .any(|line| line.trim() == "version.workspace = true"),
            "{path}"
        );
    }
}

#[test]
fn desk_và_giao_diện_không_khai_phiên_bản_riêng() {
    for path in [
        "desk/tauri.conf.json",
        "ui/package.json",
        "ui/package-lock.json",
    ] {
        let manifest: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(manifest.get("version").is_none(), "{path}");
        assert!(manifest.pointer("/packages//version").is_none(), "{path}");
    }
}

#[test]
fn mã_nguồn_không_viết_cứng_phiên_bản_flow() {
    for root in [
        "src",
        "desk/src",
        "quit/src",
        "terminal/src",
        "ui/src",
        "ui/preview",
    ] {
        for entry in ignore::Walk::new(root) {
            let entry = entry.unwrap();
            let path = entry.path();
            if matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("rs" | "ts" | "tsx")
            ) {
                let source = fs::read_to_string(path).unwrap();
                assert!(!source.contains(concat!("0.", "1.0")), "{}", path.display());
            }
        }
    }
}
