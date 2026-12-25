use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};

use flow_local::error::{Error, ErrorCode, Result, require};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::settings::SettingsFile;

const SETTINGS_KEY: &str = "worktree_setup";
const APPROVED_KEY: &str = "approved_hash";

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorktreeSetup {
    pub setup: Option<String>,
    pub archive: Option<String>,
    pub copy: Vec<String>,
    pub shared: Vec<String>,
    pub startup: String,
}

impl WorktreeSetup {
    pub fn new(
        setup: Option<String>,
        archive: Option<String>,
        copy: Vec<String>,
        shared: Vec<String>,
        startup: String,
    ) -> Self {
        Self {
            setup,
            archive,
            copy,
            shared,
            startup,
        }
    }

    pub fn commands(&self) -> SetupCommands {
        SetupCommands {
            setup: self.setup.clone(),
            archive: self.archive.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SetupCommands {
    pub setup: Option<String>,
    pub archive: Option<String>,
}

impl SetupCommands {
    fn hash_in(&self, repository: &Path) -> String {
        let approved = serde_json::json!([
            repository.to_string_lossy(),
            self.setup.as_deref(),
            self.archive.as_deref(),
        ]);
        Sha256::digest(approved.to_string())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct CopyReport {
    pub copied: Vec<String>,
    pub existing: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ResolvedWorktreeSetup {
    pub setup: Option<String>,
    pub archive: Option<String>,
    pub copy: Vec<String>,
    pub shared: Vec<String>,
    pub startup: String,
    pub source: String,
    pub approved: bool,
}

impl ResolvedWorktreeSetup {
    pub fn check_approved(&self) -> Result<()> {
        require(self.approved, ErrorCode::InvalidArgument, || {
            "approve the repository worktree commands in settings before running them".to_owned()
        })
    }
}

pub fn prepare(
    repository: &Path,
    worktree: &Path,
    setup: &ResolvedWorktreeSetup,
) -> Result<Vec<String>> {
    let copy = copy_files(repository, worktree, &setup.copy)?;
    let linked = link_shared(repository, worktree, &setup.shared)?;
    let notes = [
        ("Missing copy files", copy.missing),
        ("Copy files already present", copy.existing),
        ("Shared folders already present", linked),
    ];
    Ok(notes
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(title, items)| format!("{title}: {}", items.join(", ")))
        .collect())
}

pub fn resolve(
    repository: &Path,
    settings: &SettingsFile,
) -> Result<Option<ResolvedWorktreeSetup>> {
    let repository = repository
        .canonicalize()
        .map_err(|error| path_io("open the repository", repository, error))?;
    let values = settings.read()?;
    let personal = values
        .get(SETTINGS_KEY)
        .and_then(Value::as_object)
        .and_then(|all| all.get(&repository.to_string_lossy().to_string()))
        .and_then(Value::as_object);
    let config = if let Some(value) = personal.and_then(|value| value.get("config")) {
        serde_json::from_value::<WorktreeSetup>(value.clone()).map_err(|error| {
            Error::new(
                ErrorCode::InvalidArgument,
                "personal worktree setup settings are invalid",
            )
            .caused_by(error)
        })?
    } else {
        let path = repository.join("flow.worktree.toml");
        let contents = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(path_io("read worktree setup settings", &path, error)),
        };
        parse_config(&contents)?
    };
    let is_personal = personal.is_some_and(|value| value.contains_key("config"));
    let approved = is_personal
        || personal
            .and_then(|value| value.get(APPROVED_KEY))
            .and_then(Value::as_str)
            == Some(config.commands().hash_in(&repository).as_str());
    let source = if is_personal { "personal" } else { "repo" };
    Ok(Some(ResolvedWorktreeSetup {
        setup: config.setup,
        archive: config.archive,
        copy: config.copy,
        shared: config.shared,
        startup: config.startup,
        source: source.to_owned(),
        approved,
    }))
}

pub fn approve(repository: &Path, shown: &SetupCommands, settings: &SettingsFile) -> Result<()> {
    let repository = repository
        .canonicalize()
        .map_err(|error| path_io("open the repository", repository, error))?;
    let path = repository.join("flow.worktree.toml");
    let contents = fs::read_to_string(&path)
        .map_err(|error| path_io("read worktree setup settings", &path, error))?;
    let config = parse_config(&contents)?;
    require(
        config.commands() == *shown,
        ErrorCode::InvalidArgument,
        || "the repository worktree commands changed; read them again before approving".to_owned(),
    )?;
    let approved = shown.hash_in(&repository);
    settings.change(|values| {
        let mut all = object(values, SETTINGS_KEY)?;
        let entry = all
            .entry(repository.to_string_lossy().to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        let entry = entry
            .as_object_mut()
            .ok_or_else(invalid_personal_settings)?;
        entry.insert(APPROVED_KEY.to_owned(), Value::String(approved));
        values.insert(SETTINGS_KEY.to_owned(), Value::Object(all));
        Ok(())
    })
}

pub fn save_personal(
    repository: &Path,
    config: WorktreeSetup,
    settings: &SettingsFile,
) -> Result<()> {
    let repository = repository
        .canonicalize()
        .map_err(|error| path_io("open the repository", repository, error))?;
    if !matches!(config.startup.as_str(), "wait" | "now") {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "worktree setup startup must be \"wait\" or \"now\"",
        ));
    }
    for path in config.copy.iter().chain(config.shared.iter()) {
        validate_relative(path)?;
    }
    let value = serde_json::to_value(config).map_err(|error| {
        Error::new(
            ErrorCode::Internal,
            "cannot encode personal worktree setup settings",
        )
        .caused_by(error)
    })?;
    settings.change(|values| {
        let mut all = object(values, SETTINGS_KEY)?;
        let key = repository.to_string_lossy().to_string();
        let mut entry = match all.get(&key) {
            None => Map::new(),
            Some(Value::Object(entry)) => entry.clone(),
            Some(_) => return Err(invalid_personal_settings()),
        };
        entry.insert("config".to_owned(), value);
        all.insert(key, Value::Object(entry));
        values.insert(SETTINGS_KEY.to_owned(), Value::Object(all));
        Ok(())
    })
}

fn object(values: &Map<String, Value>, key: &str) -> Result<Map<String, Value>> {
    match values.get(key) {
        None => Ok(Map::new()),
        Some(Value::Object(object)) => Ok(object.clone()),
        Some(_) => Err(invalid_personal_settings()),
    }
}

fn invalid_personal_settings() -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        "personal worktree setup settings are invalid; the file was left unchanged",
    )
}

pub fn validate_relative(value: &str) -> Result<PathBuf> {
    let path = Path::new(value);
    if value.is_empty()
        || path.is_absolute()
        || path.components().any(|part| {
            matches!(
                part,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(invalid_path(value));
    }
    Ok(path.to_path_buf())
}

pub fn parse_config(contents: &str) -> Result<WorktreeSetup> {
    let mut config = WorktreeSetup::new(None, None, Vec::new(), Vec::new(), "wait".to_owned());
    for (line_number, line) in contents.lines().enumerate() {
        let line = strip_comment(line).trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| invalid_config(line_number + 1, "expected key = value"))?;
        let key = key.trim();
        let value = value.trim();
        match key {
            "setup" => config.setup = Some(parse_string(value, line_number + 1)?),
            "archive" => config.archive = Some(parse_string(value, line_number + 1)?),
            "startup" => config.startup = parse_string(value, line_number + 1)?,
            "copy" => config.copy = parse_array(value, line_number + 1)?,
            "shared" => config.shared = parse_array(value, line_number + 1)?,
            _ => return Err(invalid_config(line_number + 1, "unknown field")),
        }
    }
    if !matches!(config.startup.as_str(), "wait" | "now") {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "worktree setup startup must be \"wait\" or \"now\"",
        ));
    }
    for path in config.copy.iter().chain(config.shared.iter()) {
        validate_relative(path)?;
    }
    Ok(config)
}

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if character == '\\' && quoted {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character == '#' && !quoted {
            return &line[..index];
        }
    }
    line
}

fn parse_string(value: &str, line: usize) -> Result<String> {
    serde_json::from_str(value)
        .map_err(|error| invalid_config(line, &format!("expected a quoted string: {error}")))
}

fn parse_array(value: &str, line: usize) -> Result<Vec<String>> {
    let values: Vec<String> = serde_json::from_str(value).map_err(|error| {
        invalid_config(line, &format!("expected an array of quoted paths: {error}"))
    })?;
    Ok(values)
}

pub fn copy_files(source: &Path, target: &Path, files: &[String]) -> Result<CopyReport> {
    let source = source
        .canonicalize()
        .map_err(|error| path_io("open the source worktree", source, error))?;
    let target = target
        .canonicalize()
        .map_err(|error| path_io("open the target worktree", target, error))?;
    let mut report = CopyReport::default();
    for item in files {
        let relative = validate_relative(item)?;
        let from = source.join(&relative);
        let to = target.join(&relative);
        if from.exists()
            && !from
                .canonicalize()
                .map_err(|error| path_io("resolve a copy source", &from, error))?
                .starts_with(&source)
        {
            return Err(invalid_path(item));
        }
        let metadata = match fs::symlink_metadata(&from) {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => {
                return Err(Error::new(
                    ErrorCode::InvalidArgument,
                    format!(
                        "worktree setup copy source {} is not a regular file",
                        from.display()
                    ),
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                report.missing.push(item.clone());
                continue;
            }
            Err(error) => return Err(path_io("inspect a copy source", &from, error)),
        };
        if fs::symlink_metadata(&to).is_ok() {
            report.existing.push(item.clone());
            continue;
        }
        let parent = relative.parent().unwrap_or(Path::new(""));
        ensure_safe_parent(&target, parent)?;
        let mut destination = match OpenOptions::new().write(true).create_new(true).open(&to) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                report.existing.push(item.clone());
                continue;
            }
            Err(error) => return Err(path_io("create a copied file", &to, error)),
        };
        let bytes = fs::read(&from).map_err(|error| path_io("read a copy source", &from, error))?;
        destination
            .write_all(&bytes)
            .map_err(|error| path_io("write a copied file", &to, error))?;
        fs::set_permissions(&to, metadata.permissions())
            .map_err(|error| path_io("set copied file permissions", &to, error))?;
        report.copied.push(item.clone());
    }
    Ok(report)
}

pub fn link_shared(source: &Path, target: &Path, folders: &[String]) -> Result<Vec<String>> {
    let source = source
        .canonicalize()
        .map_err(|error| path_io("open the source worktree", source, error))?;
    let target = target
        .canonicalize()
        .map_err(|error| path_io("open the target worktree", target, error))?;
    let mut existing = Vec::new();
    for item in folders {
        let relative = validate_relative(item)?;
        let from = source.join(&relative);
        let to = target.join(&relative);
        if to.exists() || fs::symlink_metadata(&to).is_ok() {
            existing.push(item.clone());
            continue;
        }
        if !from.exists() {
            return Err(Error::new(
                ErrorCode::WorkspaceUnreadable,
                format!("shared worktree folder {} does not exist", from.display()),
            ));
        }
        if !from
            .canonicalize()
            .map_err(|error| path_io("resolve a shared folder", &from, error))?
            .starts_with(&source)
        {
            return Err(invalid_path(item));
        }
        let parent = relative.parent().unwrap_or(Path::new(""));
        ensure_safe_parent(&target, parent)?;
        symlink(&from, &to).map_err(|error| path_io("link a shared folder", &to, error))?;
    }
    Ok(existing)
}

fn ensure_safe_parent(root: &Path, relative: &Path) -> Result<()> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(invalid_path(&relative.display().to_string()));
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(Error::new(
                    ErrorCode::InvalidArgument,
                    format!(
                        "worktree setup destination {} is not a regular folder",
                        current.display()
                    ),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&current)
                    .map_err(|error| path_io("create a worktree setup folder", &current, error))?;
            }
            Err(error) => return Err(path_io("inspect a worktree setup folder", &current, error)),
        }
        if !current
            .canonicalize()
            .map_err(|error| path_io("resolve a worktree setup folder", &current, error))?
            .starts_with(root)
        {
            return Err(invalid_path(&relative.display().to_string()));
        }
    }
    Ok(())
}

fn invalid_path(value: &str) -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        format!("worktree setup path {value:?} must be relative and stay inside the repository"),
    )
}

fn invalid_config(line: usize, reason: &str) -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        format!("invalid flow.worktree.toml at line {line}: {reason}"),
    )
}

fn path_io(action: &str, path: &Path, error: io::Error) -> Error {
    Error::new(
        ErrorCode::WorkspaceUnreadable,
        format!("cannot {action} at {}", path.display()),
    )
    .caused_by(error)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use tempfile::TempDir;

    use crate::settings::SettingsFile;

    use super::{
        SetupCommands, WorktreeSetup, approve, copy_files, link_shared, parse_config, resolve,
        save_personal, validate_relative,
    };

    #[test]
    fn từ_chối_đường_dẫn_tuyệt_đối_và_thoát_repo() {
        for path in ["../secret", "/tmp/secret", "a/../../secret"] {
            assert!(validate_relative(path).is_err(), "{path}");
        }
        assert_eq!(
            validate_relative(".env.local").unwrap().to_str(),
            Some(".env.local")
        );
    }

    #[test]
    fn đọc_cấu_hình_toml_và_từ_chối_trường_sai() {
        let config = parse_config("setup = \"npm install\"\narchive = \"npm run archive\"\ncopy = [\".env\", \"config/local.json\"]\nshared = [\"node_modules\"]\nstartup = \"wait\"\n").unwrap();
        assert_eq!(config.setup.as_deref(), Some("npm install"));
        assert_eq!(config.copy, [".env", "config/local.json"]);
        assert_eq!(config.shared, ["node_modules"]);
        assert_eq!(config.startup, "wait");
        assert!(parse_config("setup = \"x\"\ncopy = [\"../outside\"]\n").is_err());
    }

    #[test]
    fn dấu_thăng_trong_lệnh_được_giữ_lại_và_comment_bị_bỏ() {
        let config =
            parse_config("setup = \"printf '# setup'\" # comment\nstartup = \"now\"\n").unwrap();
        assert_eq!(config.setup.as_deref(), Some("printf '# setup'"));
        assert_eq!(config.startup, "now");
    }

    #[test]
    fn chép_tệp_cài_đặt_không_ghi_đè_và_báo_tệp_thiếu() {
        let source = TempDir::new().unwrap();
        let target = TempDir::new().unwrap();
        std::process::Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(source.path())
            .status()
            .unwrap();
        std::process::Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(target.path())
            .status()
            .unwrap();
        fs::write(source.path().join(".env"), "source").unwrap();
        fs::write(target.path().join(".env"), "target").unwrap();
        let result = copy_files(
            source.path(),
            target.path(),
            &[".env".into(), "missing".into()],
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(target.path().join(".env")).unwrap(),
            "target"
        );
        assert_eq!(result.existing, vec![".env"]);
        assert_eq!(result.missing, vec!["missing"]);
    }

    #[test]
    fn liên_kết_thư_mục_chung_và_giữ_nguyên_nơi_đích_đã_tồn_tại() {
        let source = TempDir::new().unwrap();
        let target = TempDir::new().unwrap();
        fs::create_dir(source.path().join("node_modules")).unwrap();
        fs::create_dir(target.path().join("existing")).unwrap();
        let already = link_shared(source.path(), target.path(), &["node_modules".into()]).unwrap();
        assert!(already.is_empty());
        assert_eq!(
            fs::canonicalize(target.path().join("node_modules")).unwrap(),
            fs::canonicalize(source.path().join("node_modules")).unwrap()
        );
        let existing = link_shared(source.path(), target.path(), &["existing".into()]).unwrap();
        assert_eq!(existing, ["existing"]);
        assert!(target.path().join("existing").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn không_ghi_qua_liên_kết_tượng_trưng_trong_worktree_đích() {
        use std::os::unix::fs::symlink;

        let source = TempDir::new().unwrap();
        let target = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        fs::create_dir(source.path().join("config")).unwrap();
        fs::write(source.path().join("config/config.json"), "private").unwrap();
        symlink(outside.path(), target.path().join("config")).unwrap();
        assert!(copy_files(source.path(), target.path(), &["config/config.json".into()]).is_err());
        assert!(!outside.path().join("config.json").exists());
    }

    fn repo_with(contents: &str) -> (TempDir, SettingsFile) {
        let repo = TempDir::new().unwrap();
        let settings = SettingsFile::new(repo.path().join("home/settings.json"));
        write_config(&repo, contents);
        (repo, settings)
    }

    fn write_config(repo: &TempDir, contents: &str) {
        fs::write(repo.path().join("flow.worktree.toml"), contents).unwrap();
    }

    fn commands(setup: Option<&str>, archive: Option<&str>) -> SetupCommands {
        SetupCommands {
            setup: setup.map(str::to_owned),
            archive: archive.map(str::to_owned),
        }
    }

    fn is_approved(repo: &TempDir, settings: &SettingsFile) -> bool {
        resolve(repo.path(), settings).unwrap().unwrap().approved
    }

    #[test]
    fn duyệt_lưu_sha256_theo_đường_dẫn_repo_và_mất_khi_một_lệnh_đổi() {
        let first = "setup = \"echo one\"\narchive = \"echo bye\"\n";
        let (repo, settings) = repo_with(first);
        assert!(!is_approved(&repo, &settings));
        let shown = commands(Some("echo one"), Some("echo bye"));
        approve(repo.path(), &shown, &settings).unwrap();
        assert!(is_approved(&repo, &settings));
        let key = repo.path().canonicalize().unwrap();
        let saved = settings.read().unwrap()["worktree_setup"][key.to_str().unwrap()].clone();
        let expected = Command::new("/bin/sh")
            .args(["-c", "printf %s \"$1\" | shasum -a 256 | cut -c1-64", "sh"])
            .arg(format!("[{:?},\"echo one\",\"echo bye\"]", key))
            .output()
            .unwrap();
        let expected = String::from_utf8(expected.stdout).unwrap();
        assert_eq!(saved, serde_json::json!({"approved_hash": expected.trim()}));
        for changed in [
            "setup = \"echo one \"\narchive = \"echo bye\"\n",
            "setup = \"echo one\"\narchive = \"echo late\"\n",
            "setup = \"echo one\"\n",
        ] {
            write_config(&repo, changed);
            assert!(!is_approved(&repo, &settings), "{changed}");
        }
        write_config(&repo, first);
        assert!(is_approved(&repo, &settings));
    }

    #[test]
    fn duyệt_bị_từ_chối_khi_lệnh_trong_tệp_khác_lệnh_đã_hiện() {
        let (repo, settings) = repo_with("setup = \"echo new\"\n");
        let shown = commands(Some("echo old"), None);
        assert!(approve(repo.path(), &shown, &settings).is_err());
        assert!(!is_approved(&repo, &settings));
    }

    #[test]
    fn duyệt_ở_repo_này_không_dùng_được_cho_repo_khác() {
        let shown = commands(Some("npm ci"), None);
        assert_ne!(
            shown.hash_in(Path::new("/a")),
            shown.hash_in(Path::new("/b"))
        );
        assert_ne!(
            commands(Some("x"), None).hash_in(Path::new("/a")),
            commands(None, Some("x")).hash_in(Path::new("/a"))
        );
    }

    #[test]
    fn cài_đặt_cá_nhân_ghi_đè_cấu_hình_repo() {
        let repo = TempDir::new().unwrap();
        let settings = SettingsFile::new(repo.path().join("home/settings.json"));
        fs::write(
            repo.path().join("flow.worktree.toml"),
            "setup = \"echo repo\"\n",
        )
        .unwrap();
        let repository = repo
            .path()
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .to_string();
        settings.change(|values| {
            values.insert("worktree_setup".to_owned(), serde_json::json!({(repository): {"config": {"setup": "echo personal", "archive": null, "copy": [], "shared": [], "startup": "wait"}}}));
            Ok(())
        }).unwrap();
        let resolved = resolve(repo.path(), &settings).unwrap().unwrap();
        assert_eq!(resolved.setup.as_deref(), Some("echo personal"));
        assert_eq!(resolved.source, "personal");
        assert!(resolved.approved);
    }

    #[test]
    fn lưu_cài_đặt_cá_nhân_và_kiểm_đường_dẫn_trước_khi_ghi() {
        let repo = TempDir::new().unwrap();
        let settings = SettingsFile::new(repo.path().join("home/settings.json"));
        let config = WorktreeSetup::new(
            Some("echo personal".into()),
            None,
            vec![".env".into()],
            vec!["node_modules".into()],
            "wait".into(),
        );
        save_personal(repo.path(), config, &settings).unwrap();
        assert_eq!(
            resolve(repo.path(), &settings).unwrap().unwrap().source,
            "personal"
        );
        let invalid =
            WorktreeSetup::new(None, None, vec!["../outside".into()], vec![], "wait".into());
        assert!(save_personal(repo.path(), invalid, &settings).is_err());
    }
}
