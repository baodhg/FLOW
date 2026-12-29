use crate::TerminalError;
use crate::host::HOST_SOCKET_VARIABLE;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;

pub trait HostProcess: Send {
    fn ended(&mut self) -> io::Result<Option<String>>;
    fn stop(&mut self);
    fn leave(self: Box<Self>);
}

pub(crate) type HostLauncher =
    dyn Fn(&Path) -> Result<Box<dyn HostProcess>, TerminalError> + Send + Sync;

impl HostProcess for Child {
    fn ended(&mut self) -> io::Result<Option<String>> {
        Ok(self.try_wait()?.map(|status| status.to_string()))
    }

    fn stop(&mut self) {
        let _ = self.kill();
        let _ = self.wait();
    }

    fn leave(mut self: Box<Self>) {
        thread::spawn(move || self.wait());
    }
}

pub(crate) fn as_child(
    command: &mut Command,
    socket: &Path,
) -> Result<Box<dyn HostProcess>, TerminalError> {
    let child = command
        .env(HOST_SOCKET_VARIABLE, socket)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .process_group(0)
        .spawn()?;
    Ok(Box::new(child))
}
