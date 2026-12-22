# Architecture: milestone 1, byte spy

The byte spy at the end of milestone 1. Read it top to bottom: keystrokes travel down, output travels back up.

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 420}}}%%
flowchart TB
    user["Keyboard and screen"]
    outer["Outer PTY: the Rex pane<br/>line discipline set to raw, step 5"]

    subgraph spy["Parent process: the spy"]
        pstd["fd 0 and 1: outer slave"]
        pmaster["fd 3: inner master"]
        pstd <-->|"copy loop, step 6<br/>hex log to spy.log"| pmaster
    end

    inner["Inner PTY: made by openpty, step 1<br/>line discipline: echo, line editing, Ctrl-C"]
    zsh["Child process: zsh -l<br/>fd 0, 1 and 2: inner slave"]

    user <--> outer
    outer <--> pstd
    pmaster <--> inner
    inner <--> zsh
```

## Reading it

- **Two PTYs, two line disciplines.** The outer one belongs to the terminal pane. The inner one is the PTY the spy created for zsh.
- **The parent holds one end of each.** Its stdin and stdout are the outer slave, and fd 3 is the inner master. Its copy of the inner slave was dropped in step 4.
- **The child holds only the inner slave**, as fds 0, 1 and 2. Its copy of the inner master was dropped in step 3.
- **The outer line discipline is raw**, so keystrokes reach the spy one at a time and unchanged. The inner line discipline does the real work.
- **The spy is the only link** between the two PTYs. Its copy loop moves every byte across and writes each one to `spy.log`.
