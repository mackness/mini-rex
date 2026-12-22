# Mini Rex

A practice project for learning how Rex and libghostty work, by building a small copy of Rex's architecture: a server owns the PTY and streams raw bytes, and each client parses those bytes with libghostty to draw the screen.

The project is split into six milestones. Each one runs on its own and teaches one idea. Full descriptions are in [milestones.md](milestones.md).

- **1. [Byte spy](m1_byte_spy/):** run zsh in a PTY and hex-log every byte going in and out.
- **2. [Headless terminal](m2_headless_terminal/):** feed those bytes into a libghostty-vt terminal and dump its screen as plain text.
- **3. Server and client:** split into a server that owns the PTY and a Swift macOS app that draws the screen.
- **4. The attach problem:** work out what a client that connects late should be shown.
- **5. Two clients and resizing:** let several clients share one shell, and handle window size changes.
- **6. Browser client:** add a WebSocket endpoint and a web page that shows the same shell.
