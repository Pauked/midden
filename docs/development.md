# Working on midden

midden is one Rust program, for macOS only, with its window drawn by `egui`.

```sh
git config core.hooksPath .githooks   # once per clone: fmt + clippy on commit
cargo run --release                   # or add a folder: -- ~/Documents
```

Before a commit:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

- There is no `unsafe` code, and the compiler refuses it.
- Everything that only works on a Mac is in `src/mac/`.
- midden asks for files, folders and the date through one small interface, so
  the tests and the demo can stand in for a real Mac.

## Demo

An invented Mac, for screenshots and for showing people:

```sh
midden --config midden.demo.toml
```

- The config file is one line: `environment = "demo"`. midden needs no config
  file otherwise (`config.example.toml`).
- Its two disks exist only in memory and its date is always 2 November 2026.
  It can't open, list or reveal anything real.
- It opens with a scan saved two days before, and a new scan takes about two
  seconds, so the map can be seen filling in. A few things have changed since,
  so a refresh has something to show under **Changes**.
- Its settings and saved scans go in a `midden-demo` temporary folder, emptied
  each time it starts.

To draw its screens as `<dir>/<shot>/midden.png`, the same every run:

```sh
cargo run --release --example screens -- --config midden.demo.toml --out-dir <dir>
```

Or a film of it being used, as numbered pictures in `<dir>/frames`, 30 a second:

```sh
cargo run --release --example reel -- --config midden.demo.toml --out-dir <dir>
```

The pictures in `docs/images/` are from those screens, framed.

## Releases

Some versions are put on the repo's Releases page, as a signed and notarised app
with the [changelog](../CHANGELOG.md) since the last release as the notes. The
tag, the version in `Cargo.toml` and the newest heading in the changelog are the
same.
