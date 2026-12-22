use std::fs::File;
use std::io::Write;
use std::os::fd::{AsFd, AsRawFd};

use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::pty;
use nix::sys::termios::{self, SetArg, Termios};
use nix::unistd::{
    ForkResult, dup2_stderr, dup2_stdin, dup2_stdout, execvp, fork, read, setsid, write,
};

/// Puts the real terminal (stdin) in raw mode and restores it when dropped.
struct RawMode {
    saved: Termios,
}

impl RawMode {
    fn enable() -> nix::Result<Self> {
        let saved = termios::tcgetattr(std::io::stdin())?;

        let mut raw = saved.clone();
        termios::cfmakeraw(&mut raw);
        termios::tcsetattr(std::io::stdin(), SetArg::TCSANOW, &raw)?;

        Ok(Self { saved })
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = termios::tcsetattr(std::io::stdin(), SetArg::TCSANOW, &self.saved);
    }
}

/// Appends the bytes to the log in the layout of `hexdump -C`: 16 bytes per row
/// as hex, then the same bytes as text, with `.` for anything unprintable.
/// The direction is on the first row only.
fn log_bytes(log: &mut File, direction: &str, bytes: &[u8]) -> std::io::Result<()> {
    let mut rows = String::new();
    for (i, row) in bytes.chunks(16).enumerate() {
        let label = if i == 0 { direction } else { "" };
        let hex: Vec<String> = row.iter().map(|byte| format!("{byte:02x}")).collect();
        let text: String = row
            .iter()
            .map(|&byte| {
                if byte.is_ascii_graphic() || byte == b' ' {
                    byte as char
                } else {
                    '.'
                }
            })
            .collect();
        rows += &format!("{label:<3}  {:<47}  |{text}|\n", hex.join(" "));
    }
    log.write_all(rows.as_bytes())
}

/// Writes every byte. A single `write` call may take only some of them.
fn write_all(fd: impl AsFd, mut bytes: &[u8]) -> nix::Result<()> {
    while !bytes.is_empty() {
        let written = write(&fd, bytes)?;
        bytes = &bytes[written..];
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    let pty::OpenptyResult { master, slave } = pty::openpty(None, None)?;

    match unsafe { fork() }? {
        ForkResult::Child => {
            // The child only needs the slave end.
            drop(master);

            // New session, so this process has no controlling terminal.
            setsid()?;

            // Make the slave the controlling terminal of the new session.
            if unsafe { libc::ioctl(slave.as_raw_fd(), libc::TIOCSCTTY as _, 0) } == -1 {
                return Err(Errno::last().into());
            }

            // Point stdin, stdout and stderr at the slave.
            dup2_stdin(&slave)?;
            dup2_stdout(&slave)?;
            dup2_stderr(&slave)?;

            // Fds 0, 1 and 2 now refer to the slave; the original fd is spare.
            drop(slave);

            // Replace this process with a login zsh. Only returns on error.
            execvp(c"zsh", &[c"zsh", c"-l"])?;
        }
        ForkResult::Parent { .. } => {
            // The parent only needs the master end. While it held the slave too,
            // the master would never report that the shell had exited.
            drop(slave);

            let mut log = File::create("spy.log")?;
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            let mut buf = [0u8; 4096];

            // Raw mode until `_raw_mode` goes out of scope.
            let _raw_mode = RawMode::enable()?;

            let mut fds = [
                PollFd::new(stdin.as_fd(), PollFlags::POLLIN),
                PollFd::new(master.as_fd(), PollFlags::POLLIN),
            ];

            loop {
                // Sleep until the keyboard or the shell has something for us.
                poll(&mut fds, PollTimeout::NONE)?;

                // Keyboard to shell.
                if fds[0].any() == Some(true) {
                    let n = read(&stdin, &mut buf)?;
                    if n == 0 {
                        break;
                    }
                    log_bytes(&mut log, "in", &buf[..n])?;
                    write_all(&master, &buf[..n])?;
                }

                // Shell to screen. A read of 0 or an error means the shell has gone.
                if fds[1].any() == Some(true) {
                    let n = match read(&master, &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    log_bytes(&mut log, "out", &buf[..n])?;
                    write_all(&stdout, &buf[..n])?;
                }
            }
        }
    }

    Ok(())
}
