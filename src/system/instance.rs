//! One running app at a time: a new one asks the previous one to quit, and takes its place.
//!
//! The running app listens on a socket. Connecting to it is the request to quit, so the old app
//! leaves the normal way and stops its renderers, which a plain `kill` would leave running.

use std::{
    fs::File,
    io::{self, Read},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

/// How long the previous app gets to quit before it is killed.
const PATIENCE: Duration = Duration::from_secs(5);

/// Where the socket and its lock live: the session's runtime directory, else the config folder.
pub fn folder() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        home.join(".config/lwe-gpui")
    })
}

/// Makes the app running in `folder`, if any, quit, waits until it is gone, and takes its place.
pub fn take_over(folder: &Path) -> io::Result<UnixListener> {
    std::fs::create_dir_all(folder)?;
    // Two apps started at the same moment take turns, so only one of them ends up listening.
    let lock = File::create(folder.join("lwe-gpui.lock"))?;
    lock.lock()?;
    let socket = folder.join("lwe-gpui.sock");
    let pid_file = folder.join("lwe-gpui.pid");
    if let Ok(previous) = UnixStream::connect(&socket) {
        wait_until_gone(previous, &pid_file)?;
    }
    // Left behind by the previous app, or by one that crashed.
    match std::fs::remove_file(&socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(&socket)?;
    std::fs::write(&pid_file, std::process::id().to_string())?;
    Ok(listener)
}

/// The previous app keeps the connection open until it has exited.
fn wait_until_gone(mut previous: UnixStream, pid_file: &Path) -> io::Result<()> {
    previous.set_read_timeout(Some(PATIENCE))?;
    // Stuck, or frozen altogether: end it the hard way.
    if previous.read_to_end(&mut Vec::new()).is_err()
        && let Some(pid) = std::fs::read_to_string(pid_file).ok().and_then(|pid| pid.trim().parse::<u32>().ok())
        && pid != std::process::id()
    {
        // It cannot stop its renderers any more, so they go with it. Listed before it dies.
        let children = children(pid);
        Command::new("kill").arg("-KILL").arg(pid.to_string()).args(children).status()?;
    }
    Ok(())
}

/// The process ids of everything `pid` started, as Linux lists them for each of its threads.
fn children(pid: u32) -> Vec<String> {
    let Ok(threads) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return Vec::new() };
    threads
        .flatten()
        .filter_map(|thread| std::fs::read_to_string(thread.path().join("children")).ok())
        .flat_map(|list| list.split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .collect()
}

/// Listens for a newer app. `quit` gets the connection to it, which has to stay open until this
/// app has exited: that is how the newer one knows it may start.
pub fn listen(listener: UnixListener, mut quit: impl FnMut(UnixStream) + Send + 'static) {
    thread::spawn(move || {
        for newer in listener.incoming().flatten() {
            quit(newer);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_app_makes_the_previous_one_quit() {
        let folder = std::env::temp_dir().join(format!("lwe-gpui-instance-{}", std::process::id()));
        let (asked, quits) = std::sync::mpsc::channel();
        listen(take_over(&folder).unwrap(), move |newer| {
            asked.send(()).unwrap();
            drop(newer); // as if the app had exited
        });
        let second = take_over(&folder).unwrap();
        assert!(quits.try_recv().is_ok());
        drop(second);
        // A socket with nobody behind it is replaced.
        take_over(&folder).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
}
