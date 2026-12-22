# Architecture: milestone 2, headless terminal

The same stack as [milestone 1](../m1_byte_spy/architecture.md), with one addition inside the parent process: a libghostty-vt terminal that receives a copy of everything the shell writes. Read it top to bottom: keystrokes travel down, output travels back up.

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 420}}}%%
flowchart TB
    user["Keyboard and screen"]
    outer["Outer PTY: the Rex pane<br/>line discipline set to raw"]

    subgraph parent["Parent process: m2_headless_terminal"]
        pstd["fd 0 and 1: outer slave"]
        pmaster["fd 3: inner master"]
        term["libghostty-vt terminal<br/>parses output into a grid of cells"]
        pstd <-->|"copy loop"| pmaster
        pmaster -->|"output only"| term
    end

    inner["Inner PTY: same size as the Rex pane<br/>line discipline: echo, line editing, Ctrl-C"]
    zsh["Child process: zsh -l<br/>fd 0, 1 and 2: inner slave"]
    snap["snapshot.txt<br/>the grid as plain text"]

    user <--> outer
    outer <--> pstd
    pmaster <--> inner
    inner <--> zsh
    term -.->|"on Ctrl-]"| snap
```

## Reading it

- **Everything from milestone 1 is still here.** Two PTYs, the parent holding one end of each, zsh on the inner slave.
- **The terminal is fed from the master, one way.** Each chunk the parent reads from the inner master goes to the real screen and into the libghostty-vt terminal. Keystrokes never go to it.
- **Two screens are built from one stream.** Rex parses the bytes and draws them in the pane. libghostty-vt parses the same bytes and keeps its grid in memory.
- **The dotted arrow only happens on Ctrl-].** That key is not passed to zsh. The parent reads the grid and writes it to `snapshot.txt`.
- **The inner PTY has a size now.** It is created with the rows and columns of the Rex pane, and the libghostty-vt terminal is given the same.
