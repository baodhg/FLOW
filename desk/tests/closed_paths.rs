use std::error::Error;
use std::fs;

use flow_desk::agent_launch::Review;
use flow_desk::closed_paths::ClosedPaths;
use flow_desk::language::Language;
use flow_desk::settings::SettingsFile;
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

fn bench() -> Result<(TempDir, SettingsFile), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let settings = SettingsFile::new(folder.path().join("settings.json"));
    Ok((folder, settings))
}

fn names(paths: &ClosedPaths) -> Vec<&str> {
    paths
        .closed
        .iter()
        .map(|closed| closed.path.as_str())
        .collect()
}

#[test]
fn chưa_chỉnh_gì_thì_đóng_sẵn_các_nơi_giữ_khoá() -> TestResult {
    let (_folder, settings) = bench()?;
    let paths = ClosedPaths::read(&settings)?;
    for wanted in [".ssh", ".aws", ".kube", ".netrc", "Library/Cookies"] {
        assert!(names(&paths).contains(&wanted), "{wanted}");
    }
    assert!(paths.closed.iter().all(|closed| closed.is_default));
    assert!(!settings.path().exists());
    Ok(())
}

#[test]
fn thêm_không_cần_hỏi_còn_mở_phải_đồng_ý() -> TestResult {
    let (_folder, settings) = bench()?;
    let added = ClosedPaths::close(&settings, " ~/clients/keys/ ")?;
    assert!(names(&added).contains(&"clients/keys"));

    let before = fs::read_to_string(settings.path())?;
    let refused = ClosedPaths::open(&settings, ".ssh", |_| false).unwrap_err();
    assert!(refused.to_string().contains("not confirmed"), "{refused}");
    assert_eq!(fs::read_to_string(settings.path())?, before);

    let opened = ClosedPaths::open(&settings, ".ssh", |review: &dyn Review| {
        assert!(review.is_unrestricted());
        Language::ALL
            .iter()
            .all(|language| review.text(*language).contains("~/.ssh"))
    })?;
    assert!(!names(&opened).contains(&".ssh"));
    assert_eq!(opened.opened, [".ssh"]);

    ClosedPaths::open(&settings, "clients/keys", |_| true)?;
    let closed = ClosedPaths::close(&settings, "~/.ssh")?;
    assert!(names(&closed).contains(&".ssh"));
    assert_eq!(
        serde_json::from_str::<Value>(&fs::read_to_string(settings.path())?)?,
        json!({})
    );
    Ok(())
}

#[test]
fn đường_dẫn_ngoài_thư_mục_nhà_hoặc_không_rõ_bị_từ_chối() -> TestResult {
    let (_folder, settings) = bench()?;
    for path in [
        "", "~/", "~", "/etc", "../x", "~/a/../b", "./a", "a//b", "a/./b", "a\nb",
    ] {
        assert!(ClosedPaths::close(&settings, path).is_err(), "{path:?}");
    }
    assert!(ClosedPaths::open(&settings, "never-closed", |_| true).is_err());
    Ok(())
}
