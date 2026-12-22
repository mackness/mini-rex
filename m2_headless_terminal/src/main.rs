//! Milestone 2: a headless terminal.
//!
//! Like the byte spy in `m1_byte_spy`, this runs zsh in a PTY and passes
//! keystrokes and output straight through. Every byte of output is also fed to a
//! libghostty-vt terminal, which keeps the screen as a grid of cells.
//! Press Ctrl-] to write that grid to `snapshot.txt` as plain text.

use std::os::fd::{AsFd, AsRawFd};

use libghostty_vt::screen::CellWide;
use libghostty_vt::terminal::{Point, PointCoordinate};
use libghostty_vt::{Terminal, TerminalOptions};
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
use nix::pty::{self, Winsize};
use nix::sys::termios::{self, SetArg, Termios};
use nix::unistd::{
    ForkResult, dup2_stderr, dup2_stdin, dup2_stdout, execvp, fork, read, setsid, write,
};

/// The key that takes a snapshot. Ctrl-] arrives as this single byte.
const SNAPSHOT_KEY: u8 = 0x1d;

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

/// Asks the kernel how many rows and columns the real terminal has.
fn real_terminal_size() -> nix::Result<Winsize> {
    let mut size = Winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    if unsafe { libc::ioctl(libc::STDIN_FILENO, libc::TIOCGWINSZ, &mut size) } == -1 {
        return Err(Errno::last());
    }
    Ok(size)
}

/// Reads the terminal's screen cell by cell and returns it as plain text,
/// one line per row.
fn snapshot(terminal: &Terminal) -> libghostty_vt::error::Result<String> {
    let mut text = String::new();
    // The characters of one cell: a base character plus any combining marks.
    let mut cluster = ['\0'; 16];

    for y in 0..terminal.rows()? {
        let mut line = String::new();
        for x in 0..terminal.cols()? {
            let position = Point::Active(PointCoordinate { x, y: y.into() });
            let cell = terminal.grid_ref(position)?;

            // A double-width character fills two cells. The second holds nothing.
            if cell.cell()?.wide()? == CellWide::SpacerTail {
                continue;
            }

            match cell.graphemes(&mut cluster)? {
                0 => line.push(' '),
                n => line.extend(&cluster[..n]),
            }
        }
        text.push_str(line.trim_end());
        text.push('\n');
    }

    Ok(text)
}

/// Writes every byte. A single `write` call may take only some of them.
fn write_all(fd: impl AsFd, mut bytes: &[u8]) -> nix::Result<()> {
    while !bytes.is_empty() {
        let written = write(&fd, bytes)?;
        bytes = &bytes[written..];
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Give the new PTY the size of the real terminal, so programs inside lay
    // themselves out for the screen they are shown on.
    let size = real_terminal_size()?;
    if size.ws_row == 0 || size.ws_col == 0 {
        return Err("this terminal reports a size of 0 by 0, which happens \
                    inside the milestone 1 spy; exit that shell and try again"
            .into());
    }
    let pty::OpenptyResult { master, slave } = pty::openpty(&size, None)?;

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

            // The headless terminal: no window, only the state of a screen the
            // same size as the PTY. It never answers the shell's questions (no
            // `on_pty_write` handler), because the real terminal already does.
            let mut terminal = Terminal::new(TerminalOptions {
                cols: size.ws_col,
                rows: size.ws_row,
                max_scrollback: 0,
            })?;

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

                // Keyboard to shell, except the snapshot key, which stops here.
                if fds[0].any() == Some(true) {
                    let n = read(&stdin, &mut buf)?;
                    if n == 0 {
                        break;
                    }
                    if buf[..n] == [SNAPSHOT_KEY] {
                        std::fs::write("snapshot.txt", snapshot(&terminal)?)?;
                    } else {
                        write_all(&master, &buf[..n])?;
                    }
                }

                // Shell to screen. A read of 0 or an error means the shell has gone.
                if fds[1].any() == Some(true) {
                    let n = match read(&master, &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    // The same bytes go two ways: to the real screen as they
                    // are, and into the headless terminal to be parsed.
                    write_all(&stdout, &buf[..n])?;
                    terminal.vt_write(&buf[..n]);
                }
            }
        }
    }

    Ok(())
}
