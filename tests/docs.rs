use std::collections::{BTreeMap, BTreeSet};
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

fn missing_problem(entry: &str) -> Option<String> {
    let id = &entry[..7];
    let partial = entry.contains("\n    delivery: partial\n");
    let block = entry
        .split_once("\n    missing:\n")
        .map(|(_, rest)| {
            rest.lines()
                .take_while(|line| line.starts_with("      "))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let item = Regex::new(r#"^      - (code|measurement|acceptance): ".+"$"#).unwrap();
    if partial && block.is_empty() {
        return Some(format!("{id}: partial but names nothing missing"));
    }
    if !partial && entry.contains("\n    missing:") {
        return Some(format!("{id}: names something missing but is not partial"));
    }
    if let Some(line) = block.iter().find(|line| !item.is_match(line)) {
        return Some(format!("{id}: unreadable missing item: {}", line.trim()));
    }
    (partial && entry.contains("Chưa có:"))
        .then(|| format!("{id}: write what is missing under missing, not in acceptance"))
}

#[test]
fn yêu_cầu_có_một_phần_phải_nêu_còn_thiếu_mã_số_đo_hay_nghiệm_thu() {
    let problems: Vec<String> = entries()
        .iter()
        .filter_map(|entry| missing_problem(entry))
        .collect();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn phép_kiểm_phần_thiếu_bắt_được_mục_trống_sai_loại_và_đặt_sai_chỗ() {
    let entry = |delivery: &str, tail: &str| {
        format!("REQ-999\n    delivery: {delivery}\n    evidence: [a.rs]\n{tail}")
    };
    let good = "    missing:\n      - code: \"x\"\n      - measurement: \"y\"\n";
    assert_eq!(missing_problem(&entry("partial", good)), None);
    assert_eq!(missing_problem(&entry("done", "")), None);
    for (delivery, tail, reason) in [
        ("partial", "", "names nothing missing"),
        ("partial", "    missing:\n", "names nothing missing"),
        (
            "partial",
            "    missing:\n      - later: \"x\"\n",
            "unreadable",
        ),
        (
            "partial",
            "    missing:\n      - code: \"\"\n",
            "unreadable",
        ),
        ("done", good, "is not partial"),
        (
            "partial",
            "    missing:\n      - code: \"x\"\n      - \"Chưa có: y\"\n",
            "unreadable",
        ),
    ] {
        let problem = missing_problem(&entry(delivery, tail));
        assert!(
            problem.as_deref().is_some_and(|text| text.contains(reason)),
            "{delivery} {tail}: {problem:?}"
        );
    }
}

#[test]
fn req_001_và_req_004_giữ_trạng_thái_partial_khi_còn_bằng_chứng() {
    let entries = entries();
    for id in ["REQ-001", "REQ-004"] {
        let entry = entries.iter().find(|entry| entry.starts_with(id)).unwrap();
        assert!(entry.contains("    delivery: partial\n"), "{id}");
        assert!(!entry.contains("    evidence: []\n"), "{id}");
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

const DOCUMENTED: [&str; 9] = [
    "src", "tests", "docs", "assets", ".github", "desk", "quit", "ui", "web",
];
const GENERATED: [&str; 4] = [
    "ui/node_modules",
    "ui/dist",
    "desk/gen",
    "desk/permissions/autogenerated",
];

fn files_under(directory: &str) -> Vec<String> {
    let mut pending = vec![root().join(directory)];
    let mut found = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root()).unwrap().to_string_lossy();
            if path.is_dir() {
                if !GENERATED.contains(&relative.as_ref()) {
                    pending.push(path);
                }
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
    for directory in DOCUMENTED {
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
    for file in ["src", "desk/src"].into_iter().flat_map(files_under) {
        let source = fs::read_to_string(root().join(file)).unwrap();
        for found in structs.captures_iter(&source) {
            for field in captures(r"pub (\w+):", &found[2]) {
                exported.insert(format!("{}.{field}", &found[1]));
            }
        }
    }
    for known in ["Hit.path", "OpenedFolder.path"] {
        assert!(exported.contains(known), "{known} was not found");
    }
    assert_eq!(listed, exported);
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap()
}

#[test]
fn chỉ_crate_quit_được_dùng_unsafe_và_không_quá_ba_khối() {
    let workspace = read("Cargo.toml");
    assert!(workspace.contains("\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n"));
    let members = &captures(r"(?m)^members = \[(.+)\]$", &workspace)[0];
    let mut exempt = Vec::new();
    for member in captures(r#""([^"]+)""#, members) {
        if !read(&format!("{member}/Cargo.toml")).contains("\n[lints]\nworkspace = true\n") {
            exempt.push(member);
        }
    }
    assert!(workspace.contains("\n[lints]\nworkspace = true\n"));
    assert_eq!(exempt, ["quit"]);
    assert_eq!(files_under("quit/src"), ["quit/src/lib.rs"]);
    let source = read("quit/src/lib.rs");
    let shipped = source.split("#[cfg(test)]").next().unwrap();
    assert_eq!(captures(r"\b(unsafe)\b", shipped).len(), 3);
}

#[test]
fn từ_điển_thư_mục_có_đủ_mọi_thư_mục() {
    let structure = read("docs/architecture/structure.md");
    let listed = captures(r"(?m)^\| `([^`]+/)` \|", &structure);
    for top in DOCUMENTED {
        for file in files_under(top) {
            let directory = &file[..=file.rfind('/').unwrap()];
            assert!(listed.iter().any(|row| row == directory), "{directory}");
        }
    }
}

#[test]
fn bảng_tầng_đúng_với_mã_và_không_có_phụ_thuộc_ngược() {
    let overview = read("docs/architecture/overview.md");
    let row = Regex::new(r"(?m)^\| `(\w+)` \| (\d) [^|]*\| [^|]* \| ([^|]*) \|$").unwrap();
    let mut documented = BTreeMap::new();
    for found in row.captures_iter(&overview) {
        let uses: BTreeSet<String> = captures(r"`(\w+)`", &found[3]).into_iter().collect();
        let layer: u8 = found[2].parse().unwrap();
        documented.insert(found[1].to_owned(), (layer, uses));
    }
    let mut actual = BTreeMap::new();
    for file in files_under("src") {
        let name = file["src/".len()..].trim_end_matches(".rs").to_owned();
        let uses: BTreeSet<String> = captures(r"\b(?:crate|flow_local)::([a-z_]+)", &read(&file))
            .into_iter()
            .collect();
        actual.insert(name, uses);
    }
    actual.remove("lib");
    let names: Vec<&String> = documented.keys().collect();
    assert_eq!(names, actual.keys().collect::<Vec<_>>());
    for (name, (layer, uses)) in &documented {
        assert_eq!(uses, &actual[name], "{name}");
        for used in uses {
            assert!(documented[used].0 <= *layer, "{name} -> {used}");
        }
    }
    assert_eq!(cycle_in(actual), BTreeSet::new());
    let layers: BTreeMap<String, u8> = documented
        .into_iter()
        .map(|(name, (layer, _))| (name, layer))
        .collect();
    assert_eq!(layers_drawn_under(&overview, "\n## Các tầng\n"), layers);
}

fn cycle_in(mut modules: BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    loop {
        let before = modules.len();
        let remaining: BTreeSet<String> = modules.keys().cloned().collect();
        modules.retain(|_, uses| !uses.is_disjoint(&remaining));
        let used: BTreeSet<String> = modules.values().flatten().cloned().collect();
        modules.retain(|name, _| used.contains(name));
        if modules.len() == before {
            return remaining;
        }
    }
}

fn layers_drawn_under(overview: &str, heading: &str) -> BTreeMap<String, u8> {
    let section = overview.split(heading).nth(1).unwrap();
    let diagram = section.split("```").nth(1).unwrap();
    let mut layers = BTreeMap::new();
    let mut layer = 0;
    for line in diagram.lines() {
        if let Some(number) = line.chars().next().and_then(|first| first.to_digit(10)) {
            layer = u8::try_from(number).unwrap();
        }
        for name in captures(r"([a-z_]+)", line.rsplit("   ").next().unwrap()) {
            assert_eq!(layers.insert(name.clone(), layer), None, "{name} twice");
        }
    }
    layers
}

fn without_tests(source: &str) -> String {
    let tests = Regex::new(r"(?ms)^#\[cfg\(test\)\]\nmod \w+ \{\n.*?^\}").unwrap();
    tests.replace_all(source, "").into_owned()
}

fn desk_modules() -> BTreeMap<String, BTreeSet<String>> {
    let mut modules: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for file in files_under("desk/src") {
        let path = &file["desk/src/".len()..];
        if path.ends_with("/tests.rs") || ["lib.rs", "main.rs"].contains(&path) {
            continue;
        }
        let name = path.split('/').next().unwrap().trim_end_matches(".rs");
        let text = without_tests(&read(&file));
        assert!(
            !text.contains("crate::{"),
            "{file} hides the modules it uses"
        );
        let uses = modules.entry(name.to_owned()).or_default();
        uses.extend(captures(r"\bcrate::([a-z_]+)", &text));
        uses.remove(name);
    }
    modules
}

#[test]
fn tầng_của_desk_đúng_với_mã_và_không_có_vòng() {
    let modules = desk_modules();
    assert_eq!(cycle_in(modules.clone()), BTreeSet::new());
    let overview = read("docs/architecture/overview.md");
    let layers = layers_drawn_under(&overview, "\n## Các tầng của Desk\n");
    assert_eq!(
        layers.keys().collect::<Vec<_>>(),
        modules.keys().collect::<Vec<_>>()
    );
    for (name, uses) in &modules {
        for used in uses {
            assert!(layers[used] <= layers[name], "{name} -> {used}");
        }
    }
}

#[test]
fn mọi_tệp_giữ_trạng_thái_dùng_chung_đều_có_trong_bảng_trạng_thái() {
    let state = read("docs/architecture/state.md");
    let listed: BTreeSet<String> = captures(r"(?m)^\| `([\w/]+\.rs)` \|", &state)
        .into_iter()
        .collect();
    for file in &listed {
        assert!(root().join(file).exists(), "no such file {file}");
    }
    let shared =
        Regex::new(r"\b(?:Mutex|RwLock|OnceLock|RefCell)<|\b\w+: (?:Arc<)?Atomic\w+").unwrap();
    let holding: BTreeSet<String> = ["src", "desk/src", "terminal/src", "quit/src", "web/src"]
        .into_iter()
        .flat_map(files_under)
        .filter(|file| !file.ends_with("/tests.rs"))
        .filter(|file| shared.is_match(&without_tests(&read(file))))
        .collect();
    assert!(holding.contains("desk/src/git_turns.rs"));
    let missing: Vec<&String> = holding.difference(&listed).collect();
    assert_eq!(missing, Vec::<&String>::new());
}

#[test]
fn tài_liệu_theo_đúng_khung_và_có_trong_mục_lục() {
    let index = read("docs/README.md");
    let name = Regex::new(
        r"^(README|ADR-\d{4}-[a-z0-9-]+|\d{4}-\d{2}-\d{2}-[a-z0-9-]+|[a-z0-9-]+)\.(md|yaml|json)$",
    )
    .unwrap();
    for file in files_under("docs") {
        let short = file.rsplit('/').next().unwrap();
        assert!(name.is_match(short), "{file}");
        if !file.ends_with(".md") {
            continue;
        }
        let text = read(&file);
        assert_eq!(captures(r"(?m)^(# ).+$", &text).len(), 1, "{file}");
        if short.starts_with("ADR-") {
            let sections = captures(r"(?m)^## (.+)$", &text);
            assert_eq!(sections, ["Bối cảnh", "Quyết định", "Hệ quả"], "{file}");
        } else if file != "docs/README.md" {
            assert!(
                index.contains(&format!("({})", &file["docs/".len()..])),
                "{file}"
            );
        }
    }
}

#[test]
fn lõi_và_terminal_độc_lập_với_desk_và_tauri() {
    let metadata = std::process::Command::new(env!("CARGO"))
        .current_dir(root())
        .args([
            "metadata",
            "--offline",
            "--locked",
            "--no-deps",
            "--format-version",
            "1",
        ])
        .output()
        .unwrap();
    assert!(
        metadata.status.success(),
        "{}",
        String::from_utf8_lossy(&metadata.stderr)
    );
    let workspace: serde_json::Value = serde_json::from_slice(&metadata.stdout).unwrap();
    let packages = workspace["packages"].as_array().unwrap();
    for name in [
        "flow-local",
        "flow-terminal",
        "flow-quit",
        "flow-desk",
        "flow-web",
    ] {
        let package = packages.iter().find(|item| item["name"] == name).unwrap();
        let dependencies: BTreeSet<_> = package["dependencies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|dependency| dependency["name"].as_str().unwrap())
            .filter(|name| {
                packages.iter().any(|package| package["name"] == *name)
                    || *name == "tauri"
                    || name.starts_with("tauri-")
            })
            .collect();
        if name == "flow-web" {
            assert_eq!(dependencies, BTreeSet::from(["flow-desk", "tauri"]));
        } else if name == "flow-desk" {
            assert!(
                !dependencies.contains("flow-web"),
                "the released app opens a port"
            );
            for dependency in package["dependencies"].as_array().unwrap() {
                if dependency["name"] == "flow-quit" {
                    assert!(dependency["kind"].is_null());
                    assert_eq!(dependency["target"], r#"cfg(target_os = "macos")"#);
                }
            }
            for required in ["flow-local", "flow-terminal", "flow-quit", "tauri"] {
                assert!(dependencies.contains(required), "{name} -> {required}");
            }
        } else {
            assert!(dependencies.is_empty(), "{name} -> {dependencies:?}");
        }
    }
}

fn command_set(label: &str, names: Vec<String>) -> BTreeSet<String> {
    let count = names.len();
    let set: BTreeSet<_> = names.into_iter().collect();
    assert!(!set.is_empty(), "{label}: no commands found");
    assert_eq!(set.len(), count, "{label}: duplicate command");
    set
}

fn check_command_set(
    label: &str,
    expected: &BTreeSet<String>,
    found: &BTreeSet<String>,
) -> Result<(), String> {
    let missing: Vec<_> = expected.difference(found).collect();
    let extra: Vec<_> = found.difference(expected).collect();
    if missing.is_empty() && extra.is_empty() {
        return Ok(());
    }
    Err(format!("{label}: missing {missing:?}, extra {extra:?}"))
}

fn active_capabilities(config: &str) -> BTreeSet<String> {
    let value: serde_json::Value = serde_json::from_str(config).unwrap();
    let names = serde_json::from_value(value["app"]["security"]["capabilities"].clone()).unwrap();
    command_set("active capabilities", names)
}

fn is_local_window(value: &serde_json::Value, window: &str) -> bool {
    value["identifier"] == window
        && value["windows"] == serde_json::json!([window])
        && value["remote"].is_null()
        && value["webviews"].is_null()
        && (value["local"].is_null() || value["local"] == true)
}

fn capability_of(json: &str, window: &str) -> BTreeSet<String> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap();
    assert!(
        is_local_window(&value, window),
        "{window}: unexpected capability scope"
    );
    command_set(
        window,
        value["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|permission| {
                let permission = permission.as_str().unwrap();
                permission.strip_prefix("allow-").unwrap().replace('-', "_")
            })
            .collect(),
    )
}

#[test]
fn khai_báo_lệnh_desk_khớp_manifest_kiểu_trang_và_quyền_cửa_sổ() {
    let declared = command_set(
        "Rust commands",
        files_under("desk/src")
            .into_iter()
            .filter(|file| file.ends_with(".rs"))
            .flat_map(|file| {
                captures(
                    r"(?m)^#\[tauri::command[^\n]*\]\s+pub\s+(?:async\s+)?fn\s+(\w+)",
                    &read(&file),
                )
            })
            .collect(),
    );
    let registration = captures(
        r"(?ms)tauri::generate_handler!\[(.*?)^\s*\]\)",
        &read("desk/src/lib.rs"),
    );
    let registered = command_set(
        "Tauri handlers",
        captures(r"(?m)^\s+\w+::(\w+),\s*$", &registration[0]),
    );
    check_command_set("Tauri handlers", &declared, &registered).unwrap();

    let manifest = captures(
        r"(?ms)^const COMMANDS:[^\n]+?=\s*&\[(.*?)^\];",
        &read("desk/build.rs"),
    );
    let manifest = command_set("app manifest", captures(r#""([a-z_]+)""#, &manifest[0]));
    check_command_set("app manifest", &declared, &manifest).unwrap();

    let typed = command_set(
        "UI commands",
        [
            ("ui/src/core.ts", "Commands"),
            ("ui/src/mcpServers.ts", "McpCommands"),
            ("ui/src/agentUsage.ts", "UsageCommands"),
        ]
        .into_iter()
        .flat_map(|(file, name)| {
            let interfaces = captures(
                &format!(r"(?ms)^(?:export )?interface {name}[^\n]*\{{\n(.*?)^\}}"),
                &read(file),
            );
            captures(r"(?m)^  ([a-z_]+):\s*\{\s*input:", &interfaces[0])
        })
        .collect(),
    );
    check_command_set("UI commands", &declared, &typed).unwrap();

    let panel_only = BTreeSet::from(["fit_resources", "close_resources"].map(str::to_owned));
    let shared = [
        "resources",
        "resource_apps",
        "resource_device",
        "read_connection",
        "hide_secrets",
    ];
    let panel: BTreeSet<_> = shared
        .map(str::to_owned)
        .into_iter()
        .chain(panel_only.iter().cloned())
        .collect();
    let main: BTreeSet<_> = declared.difference(&panel_only).cloned().collect();
    let active = active_capabilities(&read("desk/tauri.conf.json"));
    let expected = BTreeSet::from(["main".to_owned(), "resources".to_owned()]);
    check_command_set("active capabilities", &expected, &active).unwrap();

    let main_capability = capability_of(&read("desk/capabilities/main.json"), "main");
    let panel_capability = capability_of(&read("desk/capabilities/resources.json"), "resources");
    check_command_set("main capability", &main, &main_capability).unwrap();
    check_command_set("resources capability", &panel, &panel_capability).unwrap();

    let web = read("web/src/page.rs");
    let foreground = captures(r"(?m)^const FOLDER_COMMANDS:.*?=\s*(\[[^\]]+\])", &web);
    let foreground: Vec<String> = serde_json::from_str(&foreground[0]).unwrap();
    let foreground = command_set("Web native dialogs", foreground);
    let expected = ["choose_folder", "choose_worktree_directory"]
        .map(str::to_owned)
        .into_iter()
        .collect();
    check_command_set("Web native dialogs", &expected, &foreground).unwrap();
    assert!(foreground.is_subset(&main_capability));
}

#[test]
fn phát_hiện_lệnh_thiếu_quyền_và_quyền_sang_sai_cửa_sổ() {
    let expected = BTreeSet::from(["read_changes".to_owned()]);
    let valid = r#"{"identifier":"main","windows":["main"],"permissions":["allow-read-changes"]}"#;
    let invalid = valid.replace("allow-read-changes", "allow-close-resources");
    assert!(check_command_set("main", &expected, &capability_of(valid, "main")).is_ok());
    assert_eq!(
        check_command_set("main", &expected, &capability_of(&invalid, "main")),
        Err("main: missing [\"read_changes\"], extra [\"close_resources\"]".to_owned())
    );
}

#[test]
fn phát_hiện_capability_ngoài_danh_sách_và_phạm_vi_trang_từ_xa() {
    let expected = BTreeSet::from(["main".to_owned(), "resources".to_owned()]);
    let valid = r#"{"app":{"security":{"capabilities":["main","resources"]}}}"#;
    let expanded = valid.replace(r#""resources""#, r#""resources","other""#);
    assert!(
        check_command_set(
            "active capabilities",
            &expected,
            &active_capabilities(valid)
        )
        .is_ok()
    );
    assert_eq!(
        check_command_set(
            "active capabilities",
            &expected,
            &active_capabilities(&expanded)
        ),
        Err("active capabilities: missing [], extra [\"other\"]".to_owned())
    );

    let local = serde_json::json!({"identifier": "main", "windows": ["main"]});
    let mut remote = local.clone();
    remote["remote"] = serde_json::json!({"urls": ["https://example.invalid"]});
    let mut cross_window = local.clone();
    cross_window["webviews"] = serde_json::json!(["*"]);
    assert!(is_local_window(&local, "main"));
    assert!(!is_local_window(&remote, "main"));
    assert!(!is_local_window(&cross_window, "main"));
}

fn core_boundary_uses(file: &str, source: &str) -> Vec<&'static str> {
    let boundaries = [
        (
            "src/runtime.rs",
            "HTTP client",
            r"\bureq\b|\b(?:TcpStream|TcpListener|UdpSocket)\b|\bnet\s*::\s*\*",
        ),
        (
            "src/process.rs",
            "process command",
            r"\bCommand\s*::\s*new\b|\bprocess\s*::\s*(?:\*|Command\b|\{[^}]*\bCommand\b)",
        ),
    ];
    boundaries
        .into_iter()
        .filter(|(owner, _, pattern)| {
            file != *owner && Regex::new(pattern).unwrap().is_match(source)
        })
        .map(|(_, boundary, _)| boundary)
        .collect()
}

#[test]
fn lõi_gọi_http_và_khởi_chạy_lệnh_qua_đúng_mô_đun() {
    for file in files_under("src") {
        if file.ends_with(".rs") && !file.ends_with("/tests.rs") {
            let uses = core_boundary_uses(&file, &without_tests(&read(&file)));
            assert!(uses.is_empty(), "{file}: {uses:?}");
        }
    }
}

#[test]
fn phát_hiện_lối_gọi_http_và_chạy_lệnh_nằm_ngoài_mô_đun_chủ() {
    let network = "use ureq::Agent;";
    let process = "use std::process::{Child, Command};";
    assert!(core_boundary_uses("src/runtime.rs", network).is_empty());
    assert!(core_boundary_uses("src/process.rs", process).is_empty());
    assert_eq!(
        core_boundary_uses("src/workspace.rs", network),
        ["HTTP client"]
    );
    assert_eq!(
        core_boundary_uses("src/workspace.rs", process),
        ["process command"]
    );
    for network in [
        "use std::net::TcpStream;",
        "use std::{io, net::UdpSocket};",
        "use std::net::*;",
        "extern crate ureq;",
    ] {
        assert_eq!(
            core_boundary_uses("src/workspace.rs", network),
            ["HTTP client"],
            "{network}"
        );
    }
    for process in [
        "use std::process;\nfn run() { process::Command::new(\"git\"); }",
        "use std::{fs, process::Command};",
        "use std::process::*;",
        "use std::{fs, process::{Child, Command as Start}};",
        "use tokio::process::Command;",
    ] {
        assert_eq!(
            core_boundary_uses("src/workspace.rs", process),
            ["process command"],
            "{process}"
        );
    }
    for allowed in [
        "use std::process::ExitCode;",
        "let id = std::process::id();",
        "use crate::process::{Finished, run_git};",
        "use std::net::SocketAddr;",
    ] {
        assert!(
            core_boundary_uses("src/workspace.rs", allowed).is_empty(),
            "{allowed}"
        );
    }
}

const OUTSIDE_USES: [(&str, &[&str]); 22] = [
    ("desk/src/agent_launch.rs", &["program"]),
    ("desk/src/agent_version.rs", &["program"]),
    ("desk/src/codex_stdio.rs", &["program"]),
    ("desk/src/git_actions.rs", &["program"]),
    ("desk/src/mcp_check.rs", &["program"]),
    ("desk/src/model_catalog.rs", &["program"]),
    ("desk/src/probe.rs", &["program"]),
    ("desk/src/session_host.rs", &["program"]),
    ("desk/src/session_host/app.rs", &["program"]),
    ("desk/src/session_impact/channel.rs", &["local socket"]),
    ("desk/src/session_impact/claude.rs", &["local socket"]),
    ("desk/src/terminals.rs", &["program"]),
    ("desk/src/updates.rs", &["program"]),
    ("terminal/src/client.rs", &["local socket"]),
    ("terminal/src/guard.rs", &["program"]),
    ("terminal/src/host.rs", &["local socket"]),
    ("terminal/src/launch.rs", &["program"]),
    ("terminal/src/lib.rs", &["program"]),
    ("terminal/src/process_tree.rs", &["program"]),
    ("terminal/src/wire.rs", &["local socket"]),
    ("web/src/main.rs", &["network"]),
    ("web/src/server.rs", &["network"]),
];

fn outside_uses(source: &str) -> Vec<&'static str> {
    [
        (
            "program",
            r"\bCommandBuilder\b|\bCommand\s*::\s*new\b|\bprocess\s*::\s*(?:\*|run\w*\b|Command\b|\{[^}]*\b(?:Command|run\w*)\b)|\bflow_local\s*::\s*(?:process\b|\{[^;]*\bprocess\b)",
        ),
        (
            "network",
            r"\b(?:ureq|reqwest|hyper)\b|\b(?:TcpStream|TcpListener|UdpSocket)\b|\bstd\s*::\s*net\s*::\s*\*",
        ),
        (
            "local socket",
            r"\b(?:UnixStream|UnixListener|UnixDatagram)\b|\bunix\s*::\s*net\s*::\s*\*",
        ),
    ]
    .into_iter()
    .filter(|(_, pattern)| Regex::new(pattern).unwrap().is_match(source))
    .map(|(name, _)| name)
    .collect()
}

#[test]
fn mô_đun_desk_terminal_và_web_chạy_chương_trình_hay_mở_socket_đều_có_trong_danh_sách() {
    let mut found = BTreeMap::new();
    for folder in ["desk/src", "terminal/src", "web/src", "quit/src"] {
        for file in files_under(folder) {
            if !file.ends_with(".rs") || file.ends_with("/tests.rs") {
                continue;
            }
            let uses = outside_uses(&without_tests(&read(&file)));
            if !uses.is_empty() {
                found.insert(file, uses);
            }
        }
    }
    let listed: BTreeMap<String, Vec<&str>> = OUTSIDE_USES
        .iter()
        .map(|(file, uses)| ((*file).to_owned(), uses.to_vec()))
        .collect();
    assert_eq!(found, listed);
    let overview = read("docs/architecture/overview.md");
    for (file, uses) in OUTSIDE_USES {
        let row = overview
            .lines()
            .find(|line| line.starts_with(&format!("| [{file}](../../{file})")));
        let row = row.unwrap_or_else(|| panic!("overview.md does not describe {file}"));
        let cells: Vec<&str> = row.trim_matches('|').split('|').map(str::trim).collect();
        assert!(cells.len() == 4 && cells.iter().all(|cell| !cell.is_empty()));
        if uses.contains(&"program") {
            assert!(
                row.contains("giây") || row.contains("Không đặt"),
                "{file} names no time limit and no reason"
            );
        }
    }
}

#[test]
fn nhận_ra_mọi_cách_desk_chạy_chương_trình_hay_mở_socket() {
    for source in [
        "use std::process::{Child, Command as Start};",
        "use std::{fs, process::Command};",
        "use std::process::*;",
        "fn go() { std::process::Command::new(\"curl\"); }",
        "use flow_local::process::run;",
        "use flow_local::{git, process};",
        "use portable_pty::CommandBuilder;",
    ] {
        assert_eq!(outside_uses(source), ["program"], "{source}");
    }
    for source in [
        "use std::net::{TcpListener as Door};",
        "use std::net::*;",
        "use std::{io, net::UdpSocket};",
        "fn go() { ureq::get(\"x\"); }",
    ] {
        assert_eq!(outside_uses(source), ["network"], "{source}");
    }
    for source in [
        "use std::os::unix::net::{UnixListener, UnixStream as Pipe};",
        "use std::os::unix::net::*;",
    ] {
        assert_eq!(outside_uses(source), ["local socket"], "{source}");
    }
    for source in [
        "use std::process::ExitCode;",
        "std::process::exit(1);",
        "use std::os::unix::process::CommandExt;",
        "use std::net::Ipv4Addr;",
        "pub struct CommandLine;",
    ] {
        assert!(outside_uses(source).is_empty(), "{source}");
    }
}

const FOUNDATIONS: [&str; 6] = [
    "Bàn giao",
    "Kiến trúc",
    "Lõi Rust",
    "Desk",
    "Nhiều agent",
    "MCP",
];

fn valid_evidence(text: &str) -> bool {
    let mut lines = text.trim().lines();
    let complete = match lines.next() {
        Some("**Đủ bằng chứng.**") => true,
        Some("**Chưa đủ bằng chứng.**") => false,
        _ => return false,
    };
    let mut remaining = BTreeSet::from(FOUNDATIONS);
    let mut revisions = BTreeSet::new();
    let mut ready = true;
    for row in lines.filter(|line| line.starts_with("| ")).skip(1) {
        let cells = row
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>();
        let [name, sha, command, result, errors, missing] = cells[..] else {
            return false;
        };
        let Some((passed, total)) = result.split_once('/') else {
            return false;
        };
        let (Ok(passed), Ok(total), Ok(errors)) = (
            passed.parse::<u32>(),
            total.parse::<u32>(),
            errors.parse::<u32>(),
        ) else {
            return false;
        };
        if !remaining.remove(name)
            || !(7..=40).contains(&sha.len())
            || !sha.bytes().all(|byte| byte.is_ascii_hexdigit())
            || !command.contains("--test ")
            || total == 0
            || passed.checked_add(errors) != Some(total)
            || missing.is_empty()
        {
            return false;
        }
        revisions.insert(sha);
        ready &= errors == 0 && missing == "Không";
    }
    remaining.is_empty() && complete == (ready && revisions.len() == 1)
}

#[test]
fn bảng_kiểm_sáu_nền_tảng_ghi_đủ_bằng_chứng_và_đúng_kết_luận() {
    let roadmap = read("docs/product/roadmap.md");
    let table = roadmap
        .split_once("## Kiểm chứng sáu nền tảng\n")
        .expect("missing foundation evidence")
        .1
        .split("\n## ")
        .next()
        .unwrap();
    assert!(valid_evidence(table));
}

#[test]
fn không_báo_đủ_khi_thiếu_bằng_chứng_khác_bản_hoặc_còn_test_lỗi() {
    let rows = FOUNDATIONS
        .map(|name| format!("| {name} | abc1234 | `--test docs` | 2/2 | 0 | Không |"))
        .join("\n");
    let report = format!("**Đủ bằng chứng.**\n| Tiêu chí |\n{rows}");
    assert!(valid_evidence(&report));
    for (before, after) in [
        ("2/2 | 0", "1/2 | 1"),
        ("Không", "Chưa đo"),
        ("abc1234", "def5678"),
        ("2/2", ""),
        ("--test docs", ""),
        ("Desk", "MCP"),
    ] {
        assert!(
            !valid_evidence(&report.replacen(before, after, 1)),
            "{before}"
        );
    }
    assert!(!valid_evidence(report.rsplit_once('\n').unwrap().0));
}
