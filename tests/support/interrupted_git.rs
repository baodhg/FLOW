use std::fs;
use std::path::Path;
use std::process::Command;

use crate::program::install_program;

pub fn git_interrupted_by(folder: &Path, during: &str, agent: &str) -> String {
    let found = Command::new("/bin/sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let real = String::from_utf8(found.stdout).unwrap();
    let bin = folder.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = format!(
        "#!/bin/sh\ncase \" $* \" in *\" {during} \"*) {agent};; esac\nexec '{}' \"$@\"\n",
        real.trim()
    );
    install_program(&bin.join("git"), &script);
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap())
}
