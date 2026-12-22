# Milestones

Copied from the plan doc, [Mini Rex: a libghostty practice project](https://claude.ai/artifact/NWfcEYnLd7F7e2QeAkWiBf), on 2026-12-21. The doc is the source of truth. Each milestone that has been started has its own directory, holding its code and three notes: `architecture.md`, `code-walkthrough.md` and `concepts.md`.

Each milestone runs on its own and teaches one idea. Do them in order.

## 1. Byte spy (PTY only)

Spawn zsh in a PTY, put your real terminal in raw mode, forward keystrokes, and hex-log every byte read from the master fd.

- **Learn:** echo comes from the kernel, Enter sends `\r`, colors are escape sequences like `\e[34m`.
- **Done when:** typing `ls` shows `6c 73 0d` going in and the echo plus listing coming out.
- **Directory:** [m1_byte_spy](m1_byte_spy/). Status: done.

Steps:

1. **Open the PTY.** `openpty` returns the master and slave fds.
2. **Fork.** Create a second process and branch on `ForkResult::Child` or `ForkResult::Parent`.
3. **Child: become the shell.** Start a new session with `setsid`, make the slave the controlling terminal with `TIOCSCTTY`, point fds 0, 1 and 2 at the slave with `dup2`, close the spare fds, then `execvp` zsh with `-l`.
4. **Parent: drop the slave.** Otherwise the master never reports that the shell exited.
5. **Parent: raw mode on the real terminal.** Save the settings with `tcgetattr`, apply a raw copy with `cfmakeraw` and `tcsetattr`, and restore the saved settings on exit.
6. **Parent: the copy loop.** `poll` on stdin and the master. Copy stdin to the master and the master to stdout, hex-logging both directions to a file. Stop when the master read returns `0` or an error.

## 2. Headless terminal

Feed the same bytes into a libghostty-vt terminal and print its screen grid as plain text on a keypress.

- **Learn:** bytes are a stream; the screen is state that only exists after parsing.
- **Done when:** running `htop` produces a readable text snapshot of its screen.
- **Directory:** [m2_headless_terminal](m2_headless_terminal/). Status: done.

## 3. Split into server and client

The server owns the PTY and copies raw bytes to a Unix socket. The client is a Swift macOS app: it connects, feeds the bytes to libghostty-vt through its C API, draws the grid with CoreText and sends keystrokes back.

- **Learn:** detach and reattach. The shell outlives the client.
- **Done when:** you kill the client mid-command, reconnect, and the shell is still running.

## 4. The attach problem

A late-joining client starts blank. First keep the last N KB of output and replay it on connect.

- **Learn:** why replay breaks (it can start mid escape sequence or miss a full-screen redraw), and why Rex sends a screen snapshot instead.
- **Done when:** you can explain, with an example that breaks, why snapshots beat replay.

## 5. Two clients and resizing

Route all input through the server. On resize, set the PTY size with `TIOCSWINSZ` so the shell gets SIGWINCH.

- **Learn:** one writer, many readers; decide whose window size wins.
- **Done when:** two clients type into one shell without garbling, and vim redraws on resize.

## 6. Browser client

Add a WebSocket endpoint to the server and a small web page using ghostty-web.

- **Learn:** the browser can't open a PTY; it only displays bytes from the server.
- **Done when:** the macOS app and a browser tab show the same shell at the same time.
