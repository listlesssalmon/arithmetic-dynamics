use std::{
    io::{self, Read},
    process::{Child, Command, Stdio},
};

const WATCH_PARENT: &str = "ARITHMETIC_DYNAMICS_WORKER_PIPE";

/// The coordinator owns the write end in Child::stdin for the child's lifetime.
/// The OS closes it even when the parent is killed without running destructors.
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    command.env(WATCH_PARENT, "1").stdin(Stdio::piped()).spawn()
}

pub fn monitor_parent() -> io::Result<()> {
    if std::env::var_os(WATCH_PARENT).is_some_and(|v| v == "1") {
        std::thread::Builder::new()
            .name("parent-lifetime".into())
            .spawn(|| {
                let mut stdin = io::stdin().lock();
                let mut byte = [0; 1];
                loop {
                    match stdin.read(&mut byte) {
                        Ok(0) => std::process::exit(1),
                        Ok(_) => (),
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => (),
                        Err(_) => std::process::exit(1),
                    }
                }
            })?;
    }
    Ok(())
}
