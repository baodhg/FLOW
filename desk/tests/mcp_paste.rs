use flow_desk::mcp_connection::{Destination, McpConnection, Transport};
use flow_desk::mcp_paste::{EntryProblem, Reading, read_paste};
use serde_json::json;

fn command(program: &str, arguments: &[&str]) -> McpConnection {
    McpConnection::Command {
        program: program.to_owned(),
        arguments: arguments.iter().map(|word| (*word).to_owned()).collect(),
    }
}

fn url(address: &str) -> McpConnection {
    McpConnection::Url {
        url: address.to_owned(),
        transport: Transport::Http,
    }
}

fn names(reading: &Reading) -> Vec<(&str, bool)> {
    reading
        .found
        .iter()
        .map(|found| (found.draft.name.as_str(), found.is_added))
        .collect()
}

#[test]
fn dán_một_lệnh_thì_nhận_ra_chương_trình_tham_số_biến_và_tên_gói() {
    let reading = read_paste(
        "MODE=abc npx -y @modelcontextprotocol/server-postgres@1.2 --read-only",
        [],
    );
    assert_eq!(reading.problem, None);
    let draft = &reading.found[0].draft;
    assert_eq!(draft.name, "postgres");
    assert!(
        draft.connection
            == command(
                "npx",
                &[
                    "-y",
                    "@modelcontextprotocol/server-postgres@1.2",
                    "--read-only"
                ]
            )
    );
    assert_eq!(draft.environment["MODE"], "abc");
    for (text, name) in [
        ("/opt/tools/my-server --port 1", "my-server"),
        ("npx -y \\\n  @playwright/mcp@latest", "playwright"),
        ("docker run -i --rm mcp/github", "github"),
        ("uvx mcp-server-fetch", "fetch"),
    ] {
        assert_eq!(names(&read_paste(text, [])), [(name, false)], "{text}");
    }
}

#[test]
fn dán_url_thì_tên_lấy_từ_host_và_mỗi_dòng_là_một_server() {
    let reading = read_paste(
        "https://mcp.linear.app/mcp\n\nhttp://127.0.0.1:3845/mcp\nhttps://a.example/sse",
        [],
    );
    assert_eq!(
        names(&reading),
        [("linear", false), ("127-0-0-1", false), ("a", false)]
    );
    assert!(matches!(
        reading.found[2].draft.connection,
        McpConnection::Url {
            transport: Transport::Sse,
            ..
        }
    ));
}

#[test]
fn khối_trong_ghi_chú_bản_thử_ra_đúng_từng_mục() {
    let block = r#"{"mcpServers":{"docs":{"url":"https://docs.example.com/mcp?key=abc","headers":{"X-Team":"x"}},"files":{"command":"npx","args":["-y","@modelcontextprotocol/server-filesystem","/tmp"],"env":{"MODE":"1"},"cwd":"/tmp"},"sentry":{"url":"https://mcp.sentry.dev/mcp"},"broken":{"args":[]}}}"#;
    let sentry = url("https://mcp.sentry.dev/mcp");
    let reading = read_paste(block, [("sentry", &sentry)]);
    assert_eq!(
        names(&reading),
        [("docs", false), ("files", false), ("sentry", true)]
    );
    assert_eq!(reading.found[1].ignored, ["cwd"]);
    assert_eq!(reading.unread[0].name.as_deref(), Some("broken"));
    assert_eq!(reading.unread[0].problem, EntryProblem::NeedsConnection);
    let shown = serde_json::to_string(&reading.shown()).unwrap();
    assert!(shown.contains("https://docs.example.com/mcp?key=•••"));
    assert!(shown.contains("X-Team"));
    assert!(!shown.contains("abc"));
}

#[test]
fn khối_thiếu_ngoặc_ngoài_vẫn_đọc_được() {
    let reading = read_paste(r#""docs": { "url": "https://docs.example.com/mcp" },"#, []);
    assert_eq!(names(&reading), [("docs", false)]);
}

#[test]
fn mục_sai_kiểu_thì_nêu_lý_do_và_không_tự_đổi() {
    let block = json!({ "mcpServers": {
        "a": { "command": "x", "args": "y" },
        "b": { "command": "x", "env": { "N": 1 } },
        "c": { "command": "x", "env": { "A B": "1" } },
        "d": { "url": "ftp://a.example" },
        "e": { "url": "https://a.example", "type": "ws" },
        "f": { "url": "https://a.example", "headers": { "X": "a\nb" } },
        "g": { "command": "x", "url": "https://a.example" },
        "h": "x",
    } });
    let reading = read_paste(&block.to_string(), []);
    assert!(reading.found.is_empty());
    let problems: Vec<_> = reading.unread.iter().map(|entry| entry.problem).collect();
    assert_eq!(
        problems,
        [
            EntryProblem::ArgumentsNotText,
            EntryProblem::EnvironmentNotText,
            EntryProblem::InvalidVariableName,
            EntryProblem::InvalidUrl,
            EntryProblem::UnknownTransport,
            EntryProblem::ControlCharacter,
            EntryProblem::NeedsConnection,
            EntryProblem::NotAnObject,
        ]
    );
}

#[test]
fn nội_dung_không_dùng_được_thì_báo_đúng_lý_do() {
    for (text, problem) in [
        (r#"{"mcpServers": {"a": x}}"#, EntryProblem::NotJson),
        ("[mcp_servers.a]\nx = 'y'", EntryProblem::NotABlock),
        (r#"{"mcpServers": []}"#, EntryProblem::NotABlock),
        (r#"{"mcpServers": {}}"#, EntryProblem::EmptyBlock),
        ("npx 'a", EntryProblem::UnclosedQuote),
        ("npx a\\", EntryProblem::TrailingBackslash),
        ("npx “a”", EntryProblem::CurlyQuote),
        ("npx —yes", EntryProblem::LongDash),
        ("ftp://a.example", EntryProblem::InvalidUrl),
        ("https://a.example b", EntryProblem::InvalidUrl),
        ("MODE=1", EntryProblem::MissingCommand),
        ("claude mcp add a", EntryProblem::AgentCommand),
    ] {
        let reading = read_paste(text, []);
        assert!(reading.found.is_empty(), "{text}");
        assert_eq!(reading.problem, Some(problem), "{text}");
    }
    let empty = read_paste("  ", []);
    assert!(empty.problem.is_none() && empty.found.is_empty());
    let mixed = read_paste("npx a\nnpx 'b", []);
    assert_eq!(mixed.unread[0].line, Some(2));
}

#[test]
fn trùng_tên_hoặc_trùng_kết_nối_thì_đánh_dấu_đã_có() {
    let linear = url("https://mcp.linear.app/mcp");
    let existing = || [("linear", &linear)];
    assert_eq!(
        names(&read_paste("https://mcp.linear.app/mcp", existing())),
        [("linear", true)]
    );
    assert_eq!(
        names(&read_paste(
            r#"{"linear": {"command": "other"}}"#,
            existing()
        )),
        [("linear", true)]
    );
    assert_eq!(
        names(&read_paste(
            "https://mcp.linear.app/v1\nhttps://mcp.linear.app/v2\nhttps://mcp.linear.app/v2",
            existing()
        )),
        [("linear-2", false), ("linear-3", false), ("linear-3", true)]
    );
    assert!(!command("npx", &["a b"]).is_same(&command("npx", &["a", "b"])));
}

#[test]
fn nơi_gửi_là_host_ngoài_máy_trên_máy_này_hoặc_chưa_rõ() {
    let outside = |hosts: &[&str]| Destination::Outside {
        hosts: hosts.iter().map(|host| (*host).to_owned()).collect(),
    };
    for (connection, expected) in [
        (
            url("https://mcp.sentry.dev/mcp"),
            outside(&["mcp.sentry.dev"]),
        ),
        (url("http://192.168.1.4:80/mcp"), outside(&["192.168.1.4"])),
        (url("http://127.0.0.1:3845/mcp"), Destination::Local),
        (url("http://localhost:1/"), Destination::Local),
        (url("http://[::1]:2/"), Destination::Local),
        (
            url("http://127.0.0.1.example.com/"),
            outside(&["127.0.0.1.example.com"]),
        ),
        (
            url("http://127.0.0.1@evil.example/"),
            outside(&["evil.example"]),
        ),
        (
            command(
                "npx",
                &[
                    "mcp-remote",
                    "https://a.example/sse",
                    "--db=postgres://b.example/x",
                ],
            ),
            outside(&["a.example", "b.example"]),
        ),
        (command("npx", &["x"]), Destination::Unknown),
        (
            command("npx", &["x", "http://127.0.0.1:1"]),
            Destination::Unknown,
        ),
    ] {
        assert_eq!(connection.destination(), expected);
    }
}

#[test]
fn giá_trị_bí_mật_trong_lệnh_và_url_bị_che_tại_chỗ() {
    let long = "a1".repeat(14);
    let cases = [
        (
            url("https://a.example/mcp?key=hunter2&x=hunter2#hunter2"),
            "https://a.example/mcp?key=•••&x=•••#•••".to_owned(),
        ),
        (
            url("https://hunter2@a.example/mcp?hunter2"),
            "https://•••@a.example/mcp?•••".to_owned(),
        ),
        (
            url(&format!("https://a.example/s/{long}/mcp")),
            "https://a.example/s/•••/mcp".to_owned(),
        ),
        (
            command(
                "npx",
                &["x", "--api-key", "hunter2", "--token=hunter2", "-v"],
            ),
            "npx x --api-key ••• --token=••• -v".to_owned(),
        ),
        (
            command("npx", &["x", "--header", "Authorization: hunter2"]),
            "npx x --header 'Authorization: •••'".to_owned(),
        ),
        (
            command("docker", &["run", "-e", "DB=hunter2", "x"]),
            "docker run -e DB=••• x".to_owned(),
        ),
        (
            command("npx", &["x", "--db=postgres://hunter2@localhost/app"]),
            "npx x --db=postgres://•••@localhost/app".to_owned(),
        ),
    ];
    for (connection, shown) in cases {
        assert_eq!(connection.shown().text, shown);
        assert!(!connection.hidden_values().is_empty());
    }
}
