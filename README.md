# midden

See what is filling a disk, as one picture: every folder and file is a
rectangle, sized by the space it uses.

A midden is an old rubbish heap, the kind archaeologists dig through to see
what people kept.

**Status:** early. It scans a folder and shows a map you can zoom, which fills in as
the scan runs, beside a list of what is in it. macOS only.

## Quick start

```sh
git config core.hooksPath .githooks   # once per clone: fmt + clippy on commit
cargo run --release -- ~/Documents    # any folder or disk; it is only read
```

| Do | To |
|---|---|
| Point at a block or a row in the list | See its path and size at the bottom |
| Click | Select it |
| Double-click a folder, or `Zoom In` | Show that folder on its own |
| `Esc`, `Backspace` or `Zoom Out` | Go up a folder |
| `Zoom Full` | Go back to the start |
| `List` | Hide or show the list |

Sizes are the space used on disk. A file with several hard links is counted
once, links are not followed, and other disks mounted inside the folder are
left out. Copies that share space on APFS are each counted in full.

## Docs

| Doc | Covers |
|---|---|
| [How SpaceMonger works](docs/how-spacemonger-works.md) | The original's design, and what midden does differently |
| [Changelog](CHANGELOG.md) | What changed in each version |

## Credit

Inspired by [SpaceMonger](https://github.com/seanofw/spacemonger1) by Sean
Werkema (1997). midden follows its layout method, but is written from scratch
and shares no code with it.
