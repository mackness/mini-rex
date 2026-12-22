# Concepts: milestone 2, headless terminal

The ideas the headless terminal adds on top of [milestone 1](../m1_byte_spy/concepts.md).

## The byte stream

- What comes out of the PTY's master end is one stream of bytes, in order.
- It mixes three things: text (UTF-8), single control bytes such as `0d` and `08`, and escape sequences that start with `1b` and carry instructions such as "move the cursor" or "switch to green".
- The stream comes from whatever is running in the PTY. At the prompt that is zsh; while `htop` runs, it is `htop`.
- On their own the bytes are not a picture of anything. `spy.log` from milestone 1 shows the stream as it is.

## Screen state

- The screen is a grid of cells, rows by columns, plus a cursor position.
- Each cell holds the character shown there and its style, such as colour or bold.
- The grid only exists inside whatever parsed the stream. Nothing in the PTY or the kernel holds it.
- Order matters. A sequence such as "clear to the end of the line" depends on where the cursor already is, which depends on every byte before it.

## Terminal emulators

- A terminal emulator is the program that turns the stream into the screen: it reads bytes, applies each one to the grid, and usually draws the result.
- Rex, Ghostty and Terminal.app are terminal emulators with a window.
- A headless terminal does the parsing and keeps the grid, but draws nothing.
- Two emulators given the same bytes build the same screen. In this milestone Rex and libghostty-vt each build their own from one stream.

## Cells and characters

- Most characters fill one cell.
- A double-width character, such as `漢`, fills two. The second cell is a spacer with nothing of its own.
- One cell can hold several code points: a base character plus combining marks. Together they are called a grapheme cluster.
- An empty cell holds no text. A snapshot turns it into a space.

## Snapshots

- A snapshot is the grid read out at one moment.
- As plain text it is one line per row, with no escape sequences, because colours and cursor moves have already been applied.
- It shows where things ended up, not how they got there. That difference is what milestone 4 is about.

## Window size

- The kernel stores a size, in rows and columns, for every PTY.
- The `TIOCGWINSZ` ioctl reads it and `TIOCSWINSZ` sets it. `openpty` can also set it when the PTY is created.
- Programs such as `htop` read the size to decide how to lay out their screen.
- The PTY and every terminal parsing its output have to agree on the size, or the layout comes out wrong.
- A PTY created without a size reports 0 by 0, which is what the milestone 1 spy does.
- When the size changes, the kernel sends the signal `SIGWINCH` to the program in the PTY so it can redraw. Nothing here changes the size after start; that is milestone 5.

## Questions to the terminal

- Some escape sequences are questions, such as "where is the cursor?" or "what kind of terminal are you?". The program waits for the terminal to write an answer back.
- libghostty-vt ignores these unless an `on_pty_write` handler is installed to carry its answers.
- This milestone installs none, because the real terminal sees the same bytes and already answers.

## The library

- libghostty-vt is the terminal-emulation core of Ghostty, packaged as a library: the parser and the screen state, without a window or renderer.
- The Rust crate `libghostty-vt` wraps its C API. `Terminal::new` creates a terminal, `vt_write` feeds it bytes, and `grid_ref` reads a cell.
- A terminal is not thread-safe. Create it and use it on one thread.
- Building the crate compiles Ghostty's code with Zig, which is why the repository pins Zig 0.15.2.
- The crate is pre-1.0, so its version is pinned exactly in `Cargo.toml`.

## How it fits together in Mini Rex

| Piece | In this milestone | In Rex |
|---|---|---|
| Holder of the PTY master | the parent process | the server |
| Parser of the byte stream | a libghostty-vt terminal inside the same process | a libghostty terminal inside each client |
| What is done with the grid | written to `snapshot.txt` on Ctrl-] | drawn in a window |

Milestone 3 pulls these apart: the process holding the PTY becomes the server, and the terminal moves into a separate client.
