# Code walkthrough: milestone 1, byte spy

What the code in this directory does, step by step. Unix background is in [concepts.md](concepts.md), and the picture is in [architecture.md](architecture.md).

**Status:** done. All six steps are written and checked.

**Goal:** spawn zsh in a PTY, put the real terminal in raw mode, forward keystrokes, and hex-log every byte read from the master fd.

**Done when:** typing `ls` shows `6c 73 0d` going in and the echo plus listing coming out.

**Code:** `src/main.rs` in this directory. Crates: `nix` (features `term`, `process`, `poll`, `fs`) and `libc`.

## Step 1: open the PTY (done)

- `pty::openpty(None, None)?` asks the kernel for a new PTY and returns both ends as `OwnedFd`s.
- The result is destructured into `master` and `slave`.
- `main` returns `std::io::Result<()>` so `?` can unwrap each system call. `nix` errors convert to `io::Error` automatically; step 6 changed this from `nix::Result<()>` because the log file uses `std::fs::File`.

## Step 2: fork (done)

- `unsafe { fork() }?` creates a second process that is a copy of the first.
- `match` on the `ForkResult` sends each process down its own arm: `Child` or `Parent { child }`.
- Both processes hold copies of `master` and `slave` at this point.

## Step 3: the child becomes zsh (done)

In the `Child` arm, in order:

1. `drop(master)` closes the child's copy of the master.
2. `setsid()` starts a new session, so the child has no controlling terminal.
3. `libc::ioctl(slave, TIOCSCTTY, 0)` makes the slave the controlling terminal. `nix` has no wrapper for this, so it's a raw `libc` call with a manual check for `-1`.
4. `dup2_stdin`, `dup2_stdout` and `dup2_stderr` point fds 0, 1 and 2 at the slave.
5. `drop(slave)` closes the original slave fd, which is now spare.
6. `execvp(c"zsh", &[c"zsh", c"-l"])` replaces the process with a login zsh. It only returns if it fails.

Checked by having a throwaway parent write `tty; ps …; exit` to the master: zsh reported `/dev/ttys017` as its terminal and ran as `zsh -l`.

## Step 4: the parent drops the slave (done)

- `drop(slave)` at the top of the `Parent` arm closes the parent's copy of the slave, so the master reports when the shell exits.
- After the drop, Rust refuses any further use of `slave` in the parent.

## Step 5: raw mode on the real terminal (done)

The `RawMode` struct at the top of the file owns the terminal's saved settings.

- `RawMode::enable()` saves the current settings with `tcgetattr(stdin)`, clones them, makes the clone raw with `cfmakeraw`, and applies it with `tcsetattr(stdin, SetArg::TCSANOW, …)`.
- Its `Drop` impl applies the saved settings again, so the terminal is restored whenever the value goes out of scope, including on an early return with `?`.
- The `Parent` arm holds it as `let _raw_mode = RawMode::enable()?;`. The name matters: a bare `_` would drop it immediately.
- This acts on the real terminal (the one the spy runs in), not on the new PTY.
- If stdin is not a terminal, `enable` fails and the program exits with an error.

Checked by running the binary inside a PTY and reading `stty -a`: `icanon isig echo opost` before and after the run, `-icanon -isig -echo -opost` while raw mode was on.

## Step 6: the copy loop (done)

In the `Parent` arm, after raw mode is on:

- `File::create("spy.log")` opens the log in the current directory, emptying any old one.
- `fds` holds two `PollFd`s, one for stdin and one for the master, both asking for `POLLIN` (readable).
- Each pass of the `loop` calls `poll(&mut fds, PollTimeout::NONE)`, which sleeps until at least one of the two has something.
- `fds[0].any()` is true when stdin has an event: `read` it, log the bytes as `in`, and write them to the master. A read of `0` ends the loop.
- `fds[1].any()` is true when the master has an event: `read` it, log the bytes as `out`, and write them to stdout. A read of `0` or an error means the shell has exited, and ends the loop.
- `any()` also reports a hang-up, not only readable data. That is how the loop notices the shell exiting: the next `read` then returns `0` or an error.
- When the loop ends, the arm ends, `_raw_mode` is dropped, and the terminal goes back to its saved settings.

Two helpers sit above `main`:

- `log_bytes` writes each chunk in the layout of `hexdump -C`: 16 bytes per row as hex, then the same bytes as text between `|` marks, with `.` for anything unprintable. The direction (`in` or `out`) is on the first row of a chunk only, so a row with no label continues the read above it.
- `write_all` calls `write` until every byte is taken, because one `write` may accept only part of a buffer.

Checked by running the binary inside a PTY, typing `ls` then `exit`: the log had `in   6c 73 0d` with `|ls.|` beside it, the echo and the listing as `out` lines, the listing appeared on screen, the program exited with status 0, and `stty -a` showed `icanon` before and after.

## Running it

- `cargo run -p m1_byte_spy` from the top of the repository, or plain `cargo run` from this directory, gives you a zsh that looks normal. Every byte passes through the spy on the way.
- `spy.log` is created in whichever directory you run it from.
- In a second pane, `tail -f spy.log` shows the bytes as they move. `in` lines are keystrokes; `out` lines are what the shell sends back.
- `exit` or Ctrl-D in the inner shell ends the spy and restores the terminal.
