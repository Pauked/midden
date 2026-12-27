# midden

Global rules in `~/.claude/CLAUDE.md` apply. Brief: `project/BRIEF.md` (gitignored).

- `layout`, `tree`, `view`, `query` and `size` stay pure: no files, clocks or UI. `scan` and `bulk` only ever read.
- `unsafe` is only for system calls: `getattrlistbulk` in `bulk`, whose answers are parsed with checked reads, and `getfsstat` in `volumes`.
- Shortcuts live in the table in `keys`, which the About window shows too. Keep the README table in step.
- `menu` (in the binary, not the library) only passes a `Command` to `App::ask`, and greys out what `App::offers` says no to. A new command that suits a menu goes in both.
- Never touch a drive until the user picks it: listing drives and favourites must not wake a sleeping disk.
- `App` moves between screens; `Session` is one folder's scan (new, saved or being refreshed) and `Window` draws it. What comes from the Mac is in `Mac`, so tests can stand in for it. Only the settings file and the saved scans are ever written, and only `Mac::trash` ever moves anything.
- Nothing is deleted. Something goes to the Trash only through `Session::trash_problem` (the rules are in `trash`), checked before asking and again after. A new rule needs a line in its tests.
- Changing what a saved scan holds means a new number in its `MAGIC`, so old files are ignored.
- During a scan, the scanner and the window share one tree (`SharedTree`). Hold its lock briefly, and don't rely on the order of `children` until the scan has sorted it.
- `Tree` hides how nodes are stored. Read it through its methods, so the storage can change when the scanner needs it to.
- Written from scratch: read SpaceMonger for how it behaves, but don't copy code or tests from it or its fork.
- Ask for files, folders and the date through `Disk`, never `std::fs` or the clock directly, or the demo could show something real. `MacDisk` is this Mac; `DemoDisk` is invented (`demo/contents.rs`).
- Fixtures use made-up names, never real folder names from a disk.
- Check: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`.
