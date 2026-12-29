#![expect(clippy::unwrap_used)]

use std::io::{BufReader, stdin};
use std::path::Path;
use std::process::Command;

use flow_desk::session_host::host_over;
use flow_terminal::{Supervisor, guard_sessions};

const ROLE: &str = "FLOW_DESK_TEST_ROLE";

#[test]
fn tiến_trình_phụ_của_desk_thử_nghiệm() {
    match std::env::var(ROLE).as_deref() {
        Ok("host") => {
            let supervisor = Supervisor::new(2 * 1024 * 1024).guarded_by(helper("guard"));
            host_over(supervisor).unwrap();
        }
        Ok("guard") => guard_sessions(BufReader::new(stdin())).unwrap(),
        _ => {}
    }
}

fn helper(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "session_host::tiến_trình_phụ_của_desk_thử_nghiệm",
            "--nocapture",
        ])
        .env(ROLE, role);
    command
}

pub fn hosted(folder: &Path) -> Supervisor {
    Supervisor::hosted(folder.join("hosts"), helper("host"))
}
