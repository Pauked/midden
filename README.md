# midden

See what is filling a disk, as one picture: every folder and file is a
rectangle, sized by the space it uses.

A midden is an old rubbish heap, the kind archaeologists dig through to see
what people kept.

**Status:** early. Pick a drive or folder and it shows a map you can zoom, which fills in as
the scan runs, beside a list of what is in it. macOS only.

## Quick start

```sh
git config core.hooksPath .githooks   # once per clone: fmt + clippy on commit
cargo run --release                   # or add a folder: -- ~/Documents
```

Nothing is scanned until you pick it, and it is only ever read.

| Do | To |
|---|---|
| Click a drive or favourite, or drop a folder on the window | Scan it |
| Point at a block or a row in the list | See its path and size at the bottom. Rest there for its share, files and date, or tick **Details above the list** in Settings to keep those in sight |
| Click | Select it |
| Double-click a folder | Show that folder on its own |
| Pick **Biggest Files** above the list | See the 100 largest files in the folder on show, at any depth. Double-click one to go to its folder |
| Pick **Changes** above the list, after a refresh | See what is new, gone, bigger or smaller since the scan before, at any depth. A folder with many small changes is listed as one: open it to see them. Anything only moved or renamed is left out |
| Click the yellow bar across the top | Scan again. It is there when the map is from a saved scan |
| Click **Stop** in the blue bar | Stop scanning. After a refresh the old map stays |
| Click **scanned** and its date, at the top right of the map, or **Scan History** on the start screen or in the View menu | See every scan so far: when, how long it took, how many files a second, its size, and the change since the one before. Pick one drive or folder for a chart of its size |
| Click **Find** and type part of a name, or endings like `.mkv .mp4` | See what matches in the folder on show, and how much space it takes up. Every word must be in the name, and any one of the endings will do. A folder that matches counts in full |
| Use `*` for anything and `?` for one character | Say how the whole name goes: `film*.mkv` starts with "film" and ends with ".mkv", `film*` just starts with it. Put a name with spaces in quotes: `"my film*.mkv"` |
| Click **Recent** beside it | Search for something again, or clear the list. The last 20 that found anything are kept |
| Tick **Only These** beside it | Show nothing on the map but what was found |
| Click **Name** or **Size** above the list | Sort by it. Click again to turn the order round |
| Click a folder in the path above the map | Go there |
| Click with two fingers, on an item or a part of the path across the top | Open a file, in its usual app or another, take a Quick Look, reveal it in the Finder, copy its path or move it to the Trash |
| Swipe right or left with two fingers | Go back or forward |

| Press | To |
|---|---|
| `Up`, `Down` | Move through the list, or the drives and favourites |
| Arrows, with the list hidden | Go to the next block on the map in that direction |
| `Tab` | On the start screen, move through every button. `Return` presses the one with a line round it |
| `Command`-click | Add an item to what is selected, or take it away |
| `Shift`-click, `Shift-Up`, `Shift-Down` | Select a run of items in the list |
| `Right`, `Return` or `Command-Down` | Open the selected folder, or the one a big file is in |
| `Left`, `Escape`, `Delete` or `Command-Up` | Go up a folder |
| `Shift-Command-Up` | Go to the top of the scan |
| `Command-[`, `Command-]` | Go back or forward |
| `Command-R` | Scan again |
| `Command-.` | Stop scanning |
| `Shift-Command-R` | Reveal what is selected in the Finder |
| `Space` or `Command-Y` | Take a Quick Look at what is selected |
| `Option-Command-C` | Copy the path of what is selected |
| `Command-Delete` | Move everything selected to the Trash, after asking once |
| `Shift-Command-G` | Go to a folder: type a path or part of a name. `Tab` finishes it, the arrows pick, `Return` goes |
| `Command-F` | Find files and folders by name. `Down` or `Return` goes to what was found, `Up` goes back through earlier searches, `Escape` puts the search away |
| `Shift-Command-F` | Show only what was found, or everything |
| `Command-O` or `Shift-Command-C` | Show the drives and favourites |
| `Shift-Command-O` | Choose a folder |
| `Command-1` to `Command-9` | Open a favourite |
| `Command-D` | Add or remove a favourite |
| `Command-L` | Show or hide the list |
| `Command-B` | List the 100 biggest files in the folder on show, at any depth, or the folder itself |
| `Command-E` | Show or hide free space, on a whole drive |
| `Command-J` | Colour the map by level, size or kind |
| `Command-,` | Show the settings |
| `Shift-Command-Y` | Show the scan history |
| `Control-Command-F` | Fill the screen, or stop |
| `Command-M`, `Command-W` | Minimise or close the window |
| `?` or `Command-/` | Show these shortcuts |
| `F1` | Show the help |

Most of these are in the menus too, and **Help > midden Help** has the short
version of this page.

Nothing is ever deleted, only moved to the Trash (the Bin, on a Mac in British
English), and only after asking. midden won't move a whole drive, your home folder or the usual folders in it, anything
that belongs to macOS, or anything that has changed since the scan.

Sizes are the space used on disk. A file with several hard links is counted
once, links are not followed, and other disks mounted inside the folder are
left out. Copies that share space on APFS are each counted in full. A folder
that is only in the cloud, in Dropbox, iCloud Drive and the like, is shown empty,
as nothing in it is on this Mac: midden doesn't open it, so nothing is fetched.
Files you have downloaded count in full, and those left in the cloud count as
nothing. One scan holds up to about 4.3 billion files and folders; past that it
stops, says so, and shows what it found.

During a scan of a whole drive, the blue bar across the top fills up as it goes. It
says how many of the files and folders have been read, out of about how many macOS says there are, and about how
long is left. A refresh goes by the last scan instead.

A whole drive also shows its free space, and "Not in this scan": space in use
that the scan didn't find. That is snapshots, other volumes that share the disk,
and folders midden may not read. Full Disk Access, in System Settings under
Privacy & Security, lets it read more of them.

Discs and read-only disk images are not in the list of drives, as there is
nothing to clear on them.

midden is light or dark as the Mac is, unless Settings says otherwise. Settings,
favourites and recent searches are kept in
`~/Library/Application Support/midden/settings.toml`. The window
opens where it was last time, at the same size, which macOS keeps with the app's
preferences.

The latest scan of each of the last ten folders is kept in
`~/Library/Caches/midden`, to show again without waiting, with what had changed
since the one before. These files hold the
names of your files, so only you can read them. They can be deleted at any time.
To scan a folder again from the command line without opening its saved scan:

```sh
/Applications/midden.app/Contents/MacOS/midden --fresh /
```

The scan history is in `~/Library/Application Support/midden/scan-history.toml`:
the last 1,000 scans, with a few numbers for each and no names but that of the
folder scanned. Stopped scans are listed, but nothing is compared with them.

If something looks wrong, **Help > Show Log in Finder** finds
`~/Library/Logs/midden/midden.log`: what midden opened, scanned and saved, how
long each took, and what it couldn't do. To watch it while using the app:

```sh
tail -f ~/Library/Logs/midden/midden.log
```

It has folder names in it, only you can read it, and it is never sent anywhere.
It starts again at 2 MB, keeping the last one as `midden.old.log`.

macOS asks before an app looks in Desktop, Documents, Downloads or another
drive, and hides some folders without asking. For complete sizes, turn midden on
in System Settings > Privacy & Security > Full Disk Access.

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

## Docs

| Doc | Covers |
|---|---|
| [How SpaceMonger works](docs/how-spacemonger-works.md) | The original's design, and what midden does differently |
| [Changelog](CHANGELOG.md) | What changed in each version |

## Credit

Inspired by [SpaceMonger v1](https://github.com/seanofw/spacemonger1) by Sean
Werkema (1997). midden follows its layout method, but is written from scratch
and shares no code with it.
