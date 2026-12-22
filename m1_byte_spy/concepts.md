# Concepts: milestone 1, byte spy

The Unix ideas the byte spy is built on.

## File descriptors

- An fd is a small integer a process uses to refer to something it has open: a file, pipe, socket, terminal or PTY end.
- Each process has its own fd table, and the fd is the index into it.
- Fds 0, 1 and 2 are stdin, stdout and stderr by convention. Whoever starts a program controls its input and output by choosing what those slots point to.
- New fds take the lowest free index, which is why `openpty` returned 3 and 4.
- A kernel object stays open until the last fd pointing at it closes.

## Devices

- A device is a kernel driver that appears as a file under `/dev`.
- Opening one gives an ordinary fd, but reads and writes go to the driver.
- `ioctl` sends device-specific commands that don't fit read or write, such as `TIOCSCTTY` and `TIOCSWINSZ`.
- Examples: `/dev/null` discards writes, `/dev/urandom` produces random bytes, `/dev/ttysNNN` is the slave end of a PTY, and `/dev/tty` is an alias for the controlling terminal of whichever process opens it.

## Pseudo-terminals

- A PTY is a two-way kernel channel with two ends, created by `openpty`.
- The slave end looks like a real terminal device and has a path such as `/dev/ttys017`. The shell gets this end.
- The master end is the controlling side and exists only as an fd. The terminal emulator, or the Mini Rex server, keeps this end.
- Bytes written to the master arrive at the slave as if typed, and whatever the shell writes to the slave is read from the master.
- `tty` prints the slave path of the PTY the current shell is attached to.

## Line discipline

- Kernel code sitting between the two ends of the PTY.
- In its default (canonical) mode it echoes typed characters, buffers and edits a line until Enter, and turns Ctrl-C and Ctrl-Z into signals (SIGINT, SIGTSTP).
- It also translates `\r` to `\n` on input and `\n` to `\r\n` on output.
- Programs can switch it to raw mode with `termios`. zsh, vim and htop do this.
- It comes with the PTY, so Mini Rex doesn't implement any of it.

## Processes: fork and exec

- `fork` creates one new process as a copy of the caller. It's called once and returns twice.
- The kernel tells the two apart through the return value: `0` in the child, the child's process ID in the parent. `nix` turns this into `ForkResult::Child` and `ForkResult::Parent { child }`.
- The child gets a copy of the parent's fd table. The tables are separate, but the entries point to the same kernel objects.
- `execvp` replaces the program running in a process while keeping its open fds.
- Fork, rearrange fds in the child, then exec is the standard Unix way to start a program with chosen input and output.

## Sessions and the controlling terminal

- `setsid` starts a new session, leaving the process with no controlling terminal.
- `TIOCSCTTY` makes a terminal the controlling terminal of that session, which is what lets Ctrl-C and job control reach the right processes.
- `dup2` makes one fd slot point at the same object as another. The child uses it to aim fds 0, 1 and 2 at the slave.

## The libraries

- `libc` exposes the C system calls exactly as they are: raw integers, `-1` plus `errno`, all `unsafe`.
- `nix` wraps those calls in Rust types: `Result`, `OwnedFd` and enums like `ForkResult`. The name comes from "*nix"; it's unrelated to NixOS.

## How it fits together in Mini Rex

| Process | Becomes | Holds |
|---|---|---|
| Parent | the server | the master end |
| Child | zsh | the slave end, as its fds 0, 1 and 2 |

1. `openpty` creates the PTY and returns both ends.
2. `fork` creates the second process.
3. The child drops the master, attaches the slave as its terminal, and execs zsh.
4. The parent drops the slave and keeps the master, which makes it the server.

Clients (the Swift app, the browser) hold neither end. They connect to the server over a socket, parse the bytes with libghostty and draw the screen.
