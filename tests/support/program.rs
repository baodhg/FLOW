use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

pub fn install_program(path: &Path, script: &str) {
    let draft = path.with_extension("draft");
    fs::write(&draft, script).unwrap();
    fs::set_permissions(&draft, fs::Permissions::from_mode(0o755)).unwrap();
    let copied = Command::new("/bin/cp").arg(&draft).arg(path).status();
    assert!(copied.unwrap().success(), "cannot copy {}", path.display());
    fs::remove_file(draft).unwrap();
}
