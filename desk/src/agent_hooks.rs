use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

const HOOK_FLAG: &str = "--flow-agent-hook";

#[derive(Clone, Debug, Serialize)]
pub struct HookStatus {
    pub agent: String,
    pub status: String,
    pub error: Option<String>,
}

pub struct HookConfiguration {
    home: PathBuf,
    executable: PathBuf,
}

impl HookConfiguration {
    pub fn new(home: PathBuf, executable: PathBuf) -> Self {
        Self { home, executable }
    }

    pub fn user(executable: PathBuf) -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(home, executable)
    }

    pub fn list(&self) -> Vec<HookStatus> {
        ["claude", "codex"]
            .into_iter()
            .map(|agent| self.status(agent))
            .collect()
    }

    pub fn status(&self, agent: &str) -> HookStatus {
        let path = self.path(agent);
        match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(value) if valid_shape(&value).is_err() => HookStatus {
                    agent: agent.to_owned(),
                    status: "error".to_owned(),
                    error: valid_shape(&value).err(),
                },
                Ok(value) if has_flow_hook(&value, &self.executable) => HookStatus {
                    agent: agent.to_owned(),
                    status: "installed".to_owned(),
                    error: None,
                },
                Ok(_) => HookStatus {
                    agent: agent.to_owned(),
                    status: "missing".to_owned(),
                    error: None,
                },
                Err(error) => HookStatus {
                    agent: agent.to_owned(),
                    status: "error".to_owned(),
                    error: Some(format!("{} is invalid JSON: {error}", path.display())),
                },
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => HookStatus {
                agent: agent.to_owned(),
                status: "missing".to_owned(),
                error: None,
            },
            Err(error) => HookStatus {
                agent: agent.to_owned(),
                status: "error".to_owned(),
                error: Some(format!("cannot read {}: {error}", path.display())),
            },
        }
    }

    pub fn set(&self, agent: &str, installed: bool) -> std::io::Result<HookStatus> {
        if !matches!(agent, "claude" | "codex") {
            return Err(std::io::Error::other(
                "unsupported agent hook configuration",
            ));
        }
        let path = self.path(agent);
        let before = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let mut value = match &before {
            Some(bytes) => serde_json::from_slice::<Value>(bytes).map_err(std::io::Error::other)?,
            None => serde_json::json!({}),
        };
        if !value.is_object() {
            return Err(std::io::Error::other(
                "agent hook configuration must be a JSON object",
            ));
        }
        if installed {
            add_flow_hooks(&mut value, &self.executable)?;
        } else if has_flow_hook(&value, &self.executable) {
            remove_flow_hooks(&mut value, &self.executable);
        } else {
            return Ok(self.status(agent));
        }
        if !installed && let Some(saved) = matching_backup(&path, &value)? {
            backup_and_replace(&path, before.as_deref(), &saved)?;
            return Ok(self.status(agent));
        }
        let mut after = serde_json::to_vec_pretty(&value).map_err(std::io::Error::other)?;
        after.push(b'\n');
        if before.as_deref() != Some(after.as_slice()) {
            backup_and_replace(&path, before.as_deref(), &after)?;
        }
        Ok(self.status(agent))
    }

    fn path(&self, agent: &str) -> PathBuf {
        match agent {
            "claude" => self.home.join(".claude/settings.json"),
            "codex" => self.home.join(".codex/hooks.json"),
            _ => self.home.join(".flow/invalid-hooks.json"),
        }
    }
}

fn has_flow_hook(value: &Value, executable: &Path) -> bool {
    value
        .get("hooks")
        .is_some_and(|hooks| hook_entries(hooks).any(|entry| is_flow_hook(entry, executable)))
}

fn hook_entries(value: &Value) -> impl Iterator<Item = &Value> {
    value
        .as_object()
        .into_iter()
        .flat_map(|hooks| hooks.values())
        .flat_map(|entries| entries.as_array().into_iter().flatten())
}

fn is_flow_hook(entry: &Value, executable: &Path) -> bool {
    let marker = format!("{} {HOOK_FLAG}", shell_quote(&executable.to_string_lossy()));
    entry.to_string().contains(&marker)
}

fn valid_shape(value: &Value) -> Result<(), String> {
    let Some(object) = value.as_object() else {
        return Err("agent hook configuration must be a JSON object".to_owned());
    };
    let Some(hooks) = object.get("hooks") else {
        return Ok(());
    };
    let Some(hooks) = hooks.as_object() else {
        return Err("the hooks field must be an object".to_owned());
    };
    for (name, entries) in hooks {
        if !entries.is_array() {
            return Err(format!("the {name} hooks entry must be an array"));
        }
    }
    Ok(())
}

fn add_flow_hooks(value: &mut Value, executable: &Path) -> std::io::Result<()> {
    let Some(root) = value.as_object_mut() else {
        return Err(std::io::Error::other(
            "agent hook configuration must be a JSON object",
        ));
    };
    let hooks = root.entry("hooks").or_insert_with(|| serde_json::json!({}));
    if !hooks.is_object() {
        return Err(std::io::Error::other("the hooks field must be an object"));
    }
    let events = [
        ("UserPromptSubmit", "working"),
        ("PermissionRequest", "waiting"),
        ("Stop", "done"),
    ];
    for (name, event) in events {
        let command = format!(
            "{} {HOOK_FLAG} {event}",
            shell_quote(&executable.to_string_lossy())
        );
        let group =
            serde_json::json!({"matcher":"", "hooks":[{"type":"command", "command": command}]});
        let Some(hook_map) = hooks.as_object_mut() else {
            return Err(std::io::Error::other("the hooks field must be an object"));
        };
        let list = hook_map
            .entry(name)
            .or_insert_with(|| serde_json::json!([]));
        if let Some(entries) = list.as_array_mut() {
            if !entries.iter().any(|entry| is_flow_hook(entry, executable)) {
                entries.push(group);
            }
        } else {
            return Err(std::io::Error::other(format!(
                "the {name} hooks entry must be an array"
            )));
        }
    }
    Ok(())
}

fn matching_backup(path: &Path, current_without_flow: &Value) -> std::io::Result<Option<Vec<u8>>> {
    let parent = path.parent().unwrap_or(Path::new("."));
    let prefix = format!(
        "{}.bak-",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    let mut backups = fs::read_dir(parent)?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .collect::<Vec<_>>();
    backups.sort_by_key(|entry| entry.file_name());
    for entry in backups.into_iter().rev() {
        let bytes = fs::read(entry.path())?;
        if serde_json::from_slice::<Value>(&bytes).ok().as_ref() == Some(current_without_flow) {
            return Ok(Some(bytes));
        }
    }
    Ok(None)
}

fn remove_flow_hooks(value: &mut Value, executable: &Path) {
    let Some(hooks) = value.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    hooks.retain(|_, list| {
        if let Some(entries) = list.as_array_mut() {
            entries.retain(|entry| !is_flow_hook(entry, executable));
            !entries.is_empty()
        } else {
            true
        }
    });
    if hooks.is_empty()
        && let Some(root) = value.as_object_mut()
    {
        root.remove("hooks");
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn backup_and_replace(path: &Path, before: Option<&[u8]>, after: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    if let Some(before) = before {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let backup = parent.join(format!("{name}.bak-{stamp}"));
        write_private(&backup, before)?;
    }
    let temporary = path.with_extension(format!("flow-{}.tmp", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| {
        let mut file = options.open(&temporary)?;
        file.write_all(after)?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct HookEvent {
    pub session: String,
    pub event: String,
    pub question: Option<String>,
    pub at_ms: u64,
}

#[derive(Debug, Default)]
pub struct HookReport {
    pub events: Vec<HookEvent>,
    pub invalid_lines: usize,
}

pub struct HookStore {
    path: PathBuf,
}

impl HookStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn record(&self, event: HookEvent) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        let mut line = serde_json::to_vec(&event)?;
        line.push(b'\n');
        file.write_all(&line)
    }

    pub fn read(&self) -> std::io::Result<HookReport> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(HookReport::default());
            }
            Err(error) => return Err(error),
        };
        let mut report = HookReport::default();
        for line in BufReader::new(file).split(b'\n') {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            match serde_json::from_slice(&line) {
                Ok(event) => report.events.push(event),
                Err(_) => report.invalid_lines += 1,
            }
        }
        Ok(report)
    }
}

pub fn record_from_environment(payload: &str, event: &str) -> std::io::Result<()> {
    let (Some(path), Some(session), Some(event)) = (
        std::env::var_os("FLOW_AGENT_HOOK_STATE"),
        std::env::var("FLOW_AGENT_HOOK_SESSION").ok(),
        Some(event.to_owned()),
    ) else {
        return Ok(());
    };
    let question = serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .or_else(|| value.get("prompt"))
                .or_else(|| value.get("reason"))
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string())
                })
                .or_else(|| {
                    value
                        .get("tool_name")
                        .and_then(serde_json::Value::as_str)
                        .map(|name| {
                            let input = value
                                .get("tool_input")
                                .map_or_else(String::new, ToString::to_string);
                            if input.is_empty() {
                                name.to_owned()
                            } else {
                                format!("{name}: {input}")
                            }
                        })
                })
        });
    let at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    HookStore::new(PathBuf::from(path)).record(HookEvent {
        session,
        event,
        question,
        at_ms,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use tempfile::tempdir;

    use super::{HookConfiguration, HookEvent, HookStore};

    #[test]
    fn ghi_mot_dong_json_quyen_0600_va_dem_dong_hong() {
        let directory = tempdir().unwrap();
        let store = HookStore::new(directory.path().join("hooks.jsonl"));
        store
            .record(HookEvent {
                session: "session 1".to_owned(),
                event: "waiting".to_owned(),
                question: Some("Run tests?".to_owned()),
                at_ms: 12,
            })
            .unwrap();
        let path = directory.path().join("hooks.jsonl");
        let contents = fs::read_to_string(&path).unwrap();
        assert_eq!(contents.lines().count(), 1);
        assert_eq!(
            serde_json::from_str::<HookEvent>(contents.trim())
                .unwrap()
                .question
                .as_deref(),
            Some("Run tests?")
        );
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn dong_json_hong_duoc_dem_ma_khong_lam_sap() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        fs::write(
            &path,
            "{broken}\n{\"session\":\"s\",\"event\":\"working\",\"question\":null,\"at_ms\":1}\n",
        )
        .unwrap();
        let report = HookStore::new(path).read().unwrap();
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.invalid_lines, 1);
    }

    #[test]
    fn cai_dat_va_go_dung_hook_flow_giu_muc_khac_va_sao_luu() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home with space");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/Applications/FLOW Desk"));
        let path = home.join(".claude/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "{\n  \"theme\": \"dark\",\n  \"hooks\": {\"Other\": [{\"matcher\": \"keep\"}]}\n}\n",
        )
        .unwrap();
        let original = fs::read(&path).unwrap();
        assert_eq!(config.set("claude", true).unwrap().status, "installed");
        assert!(fs::read_dir(path.parent().unwrap()).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".bak-")
        }));
        assert_eq!(config.set("claude", false).unwrap().status, "missing");
        let restored_bytes = fs::read(&path).unwrap();
        assert_eq!(restored_bytes, original);
        let restored: serde_json::Value = serde_json::from_slice(&restored_bytes).unwrap();
        assert_eq!(restored["theme"], "dark");
        assert_eq!(restored["hooks"]["Other"][0]["matcher"], "keep");
        assert!(restored["hooks"].get("UserPromptSubmit").is_none());
    }

    #[test]
    fn cau_hinh_loi_khong_bi_ghi_de() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/flow"));
        let path = home.join(".codex/hooks.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "broken").unwrap();
        assert_eq!(
            config.set("codex", true).unwrap_err().kind(),
            std::io::ErrorKind::Other
        );
        assert_eq!(fs::read(path).unwrap(), b"broken");
        assert_eq!(config.status("codex").status, "error");
    }

    #[test]
    fn cai_dat_codex_dung_hooks_json_va_ghi_lenh_da_quoted() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/flow app/flow-desk"));
        let status = config.set("codex", true).unwrap();
        assert_eq!(status.status, "installed");
        let path = home.join(".codex/hooks.json");
        let value: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(
            value["hooks"]["PermissionRequest"]
                .to_string()
                .contains("'/flow app/flow-desk'")
        );
        assert!(
            value["hooks"]["Stop"]
                .to_string()
                .contains("--flow-agent-hook done")
        );
    }
}
