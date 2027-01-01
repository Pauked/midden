# midden

Global rules in `~/.claude/CLAUDE.md` apply. Brief: `project/BRIEF.md` (gitignored).

- `layout`, `tree`, `view`, `query`, `find` and `size` stay pure: no files, clocks or UI. `scan` and `listing` only ever read.
- Everything that only works on a Mac is in `mac`, which the rest knows as `system`. Nothing else may use `objc2`, `muda` or `rfd`, so that another system could have its own folder.
- There is no `unsafe` code, and the compiler refuses it (`[lints.rust]` in `Cargo.toml`). What it would have been for is done with the standard library or a macOS program: folders with `fs::read_dir`, drives with `df` and `mount`, Quick Look with `qlmanage`.
- Shortcuts live in the table in `keys`, which the Keyboard Shortcuts window shows too. Keep the table in `docs/using-midden.md` in step.
- `mac/menu` only passes a `Command` to `App::ask`, and greys out what `App::offers` says no to. A new command that suits a menu goes in both.
- Never touch a drive until the user picks it: listing drives and favourites must not wake a sleeping disk.
- `App` moves between screens; `Session` is one folder's scan (new, saved or being refreshed) and `Window` draws it. What comes from the Mac is in `Mac`, so tests can stand in for it. Each has a folder of its own for its parts, such as `app/commands`, `session/work` and `window/on_map`: put new code in one of those, not in the file above them. Only the settings file, the saved scans, the folders scanned again since (`parts`), the scan history (`records`) and the file named with `--to` are ever written, and only `Mac::trash` ever moves anything.
- Nothing is deleted. Something goes to the Trash only through `Session::trash_problem` (the rules are in `mac/protected`), checked before asking and again after. A new rule needs a line in its tests.
- Changing what a saved scan holds means a new number in the `MAGIC` in `cache`, so old files are ignored. Not so for `scan_file`: a record may be all there is of a drive, so a new number there goes on reading the old ones.
- `scan_mode` replaces a record only with a whole new one of the same folder. A new way for a scan to fail needs a line in its tests.
- `changes` compares two scans when a refresh ends, while both are in memory, and only the differences are saved. It stays pure too; `changes_file` writes it.
- A folder scanned again by itself goes into a copy of the whole tree (`Tree::with_folder`), which takes its place only when all went well. It must not count a file with another name outside the folder twice. When each was is in `parts`, a file beside the saved scan, so the scan's own format and date stay as they are.
- `compare` is between two disks, which may write a name or use space differently, so it goes by its own rules (`compare/names`) and not those of `changes`. It is pure; `compare_mode` has the files. What a scan couldn't read is never called missing, or the same.
- During a scan, the scanner and the window share one tree (`SharedTree`). Hold its lock briefly, use `read` unless changing it, never call `read` twice on one thread, and don't rely on the order of `children` until the scan has sorted it.
- `find` works out what matches for every folder in one look, off the main thread (`search`). Anything that takes more than a few milliseconds on a disk of millions of files belongs there too, as speed is the point of midden.
- When what the app does changes, `help` has to say so as well as `docs/using-midden.md`, and the README if it is one of the main things. A test tries its search examples.
- The README is for people deciding whether to use midden: pictures and plain words. How it works and how to build it go in `docs/`.
- The Trash is named by `words::trash`, settled once at the start. Never write the word for the user any other way.
- `Tree` hides how nodes are stored. Read it through its methods, so the storage can change when the scanner needs it to.
- Written from scratch: read SpaceMonger for how it behaves, but don't copy code or tests from it or its fork.
- Ask for files, folders and the date through `Disk`, never `std::fs` or the clock directly, or the demo could show something real. `MacDisk` is this Mac; `DemoDisk` is invented (`demo/contents.rs`).
- Fixtures use made-up names, never real folder names from a disk.
- Check: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`.
