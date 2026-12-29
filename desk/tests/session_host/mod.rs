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
    Supervisor::hosted(folder.join("hosts"), held_back(folder))
}

pub const BEGUN: &str = "host-begun";
pub const HOLD: &str = "host-hold";

fn held_back(folder: &Path) -> Command {
    let host = helper("host");
    let script = "while [ -e \"$2\" ]; do touch \"$1\"; sleep 0.02; done; shift 2; exec \"$@\"";
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", script, "sh"])
        .args([folder.join(BEGUN), folder.join(HOLD)])
        .arg(host.get_program())
        .args(host.get_args())
        .env(ROLE, "host");
    command
}
