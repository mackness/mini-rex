# Code walkthrough: milestone 2, headless terminal

What the code in this directory does. The ideas behind it are in [concepts.md](concepts.md), and the picture is in [architecture.md](architecture.md).

**Status:** done.

**Goal:** feed the same bytes into a libghostty-vt terminal and print its screen grid as plain text on a keypress.

**Done when:** running `htop` produces a readable text snapshot of its screen.

**Code:** `src/main.rs` in this directory. Crates: `nix` and `libc` as before, plus `libghostty-vt`, pinned to `=0.2.2`.

The file starts as a copy of the [milestone 1 spy](../m1_byte_spy/code-walkthrough.md): the same `RawMode`, `write_all`, fork, child setup and `poll` loop. The hex log is gone. What follows is only what is different.

## The PTY gets a size

- `real_terminal_size()` asks the kernel for the rows and columns of the real terminal, with the `TIOCGWINSZ` ioctl on stdin.
- `pty::openpty(&size, None)` creates the PTY with that size. The spy passes `None`, which leaves the size at 0 by 0.
- Programs such as `htop` ask the PTY for its size to lay out their screen, so the PTY, the real terminal and the headless terminal all have to agree.

## The headless terminal

- `Terminal::new(TerminalOptions { cols, rows, max_scrollback: 0 })` creates a terminal with no window: only the state of a screen, with the same size as the PTY.
- It is created in the parent, after the fork, so only one process owns it.
- No `on_pty_write` handler is installed. Some programs ask the terminal questions and wait for a reply. The real terminal already answers those, so a second answer from the headless one would be a duplicate.

## Output goes two ways

In the loop, each chunk read from the master is:

1. written to stdout unchanged, so the real terminal still shows the shell, and
2. passed to `terminal.vt_write(...)`, which parses the bytes and updates the grid.

The same bytes go to both. The real terminal and the headless one each build their own copy of the screen from them.

## The snapshot key

- `SNAPSHOT_KEY` is `0x1d`, the byte Ctrl-] sends.
- When a read from stdin is exactly that byte, it is not forwarded to the shell. Instead `snapshot(&terminal)` runs and the result is written to `snapshot.txt`, replacing any old one.

## Reading the grid

`snapshot` walks the screen one cell at a time:

- The outer loop goes over rows `0..terminal.rows()`, the inner over columns `0..terminal.cols()`.
- `terminal.grid_ref(Point::Active(...))` gives a reference to the cell at that position. `Active` means the part of the screen the cursor can move in, not the scrollback.
- `graphemes(&mut cluster)` copies the cell's characters into a small buffer and returns how many there are. `0` means an empty cell, which becomes a space.
- A double-width character, such as a Chinese character, fills two cells. The second is marked `CellWide::SpacerTail` and is skipped.
- Trailing spaces are trimmed from each row, and every row ends with a newline.

The result has no escape sequences: colours and cursor movement have already been applied to the grid.

Checked by running the program inside a 100 by 30 PTY, starting `htop`, pressing Ctrl-], then quitting. `snapshot.txt` had 30 lines showing htop's meters, process table and function-key bar, with no escape bytes. A second run with `echo` and a line containing `漢字` came out correctly too. Both runs exited with status 0 and restored the terminal.

## Running it

- `cargo run -p m2_headless_terminal` from the top of the repository, or plain `cargo run` from this directory, starts it.
- Use the shell as normal, then press Ctrl-] at any point and read `snapshot.txt` in a second pane. It is created in whichever directory you ran the program from.
- The first build compiles Ghostty's library with Zig and needs Zig 0.15.2. `mise.toml` at the top of the repository pins that version.

## Limits

- Resizing the pane after start is not handled; the PTY and the headless terminal keep the starting size. That is milestone 5.
- It refuses to start in a terminal that reports a size of 0 by 0, which is what the shell inside the milestone 1 spy reports. libghostty-vt cannot create a terminal with no rows or columns.
- A program that turns on the kitty keyboard protocol, such as Neovim, may make Ctrl-] arrive as a longer sequence, in which case the snapshot key stops working while it runs. This is expected from how that protocol works but has not been tested.
