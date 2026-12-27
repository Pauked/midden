# midden

Global rules in `~/.claude/CLAUDE.md` apply. Brief: `project/BRIEF.md` (gitignored).

- `layout`, `tree`, `view` and `size` stay pure: no files, clocks or UI. `scan` and `bulk` only ever read.
- `bulk` holds the only `unsafe` code: one system call. Everything it returns is parsed with checked reads.
- During a scan, the scanner and the window share one tree (`SharedTree`). Hold its lock briefly, and don't rely on the order of `children` until the scan has sorted it.
- `Tree` hides how nodes are stored. Read it through its methods, so the storage can change when the scanner needs it to.
- Written from scratch: read SpaceMonger for how it behaves, but don't copy code or tests from it or its fork.
- Fixtures use made-up names, never real folder names from a disk.
- Check: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`.
