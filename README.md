# midden

See what is filling a disk, as one picture: every folder and file is a box, and
the bigger the box, the more space it takes.

![A whole disk as nested coloured boxes, with its free space beside them and a list of the largest folders on the right](docs/images/map.png)

I have fond memories of [SpaceMonger](https://github.com/seanofw/spacemonger1),
Sean Werkema's Windows program from 1997. One look told you where the space had
gone. I wanted that on a Mac, with the classic colours, so I built midden. A
midden is an old rubbish heap, the kind archaeologists dig through to see what
people kept.

## What it does

- **Draws the map while it scans**, so there is something to look at within a
  second or two. A drive of 1.7 million files takes about 20 seconds.
- **Shows the free space too**, and what is in use that it couldn't find, so the
  picture adds up to the size of the disk.
- **Lists the biggest files**, wherever they are.
- **Finds files by name**, such as `.mkv` or `film*`, and says how much space
  they take up between them.
- **Says what has changed** since the last scan: what is new, gone, bigger or
  smaller.
- **Keeps a record of a drive** from the command line, in case it fails, and says
  what is missing from a backup.
- **Moves things to the Trash**, after asking.
- **Works from the keyboard**, with the Finder's own shortcuts.

![The same disk coloured by kind of file, with a key along the bottom: videos, pictures, disk images, build files and the rest](docs/images/kinds.png)

*Coloured by kind of file*

![Every video on the disk found and lit up on the map, with the rest dimmed, and listed with the largest first](docs/images/find.png)

*Every video on the disk, and what they come to*

![A list of what has changed in two days: a new film, an old virtual machine gone, and build files that have grown](docs/images/changes.png)

*What has changed in two days*

The pictures are of an invented Mac.

## Get it

midden needs a Mac with Apple silicon and macOS 13 or later.

1. Download the zip from the [latest release](https://github.com/Pauked/midden/releases/latest) and unzip it.
2. Drag midden to Applications and open it.
3. For complete sizes, turn midden on in System Settings > Privacy & Security >
   Full Disk Access. Without it, macOS hides some folders.

Or build it, with [Rust](https://rustup.rs) installed: `cargo run --release`.

## What it does with your files

- **It only reads names, sizes and dates.** It never opens a file to scan it, and
  scans nothing until you pick it.
- **It never deletes.** What you ask it to remove goes to the Trash, after a
  question, and it refuses anything that belongs to macOS.
- **It sends nothing anywhere.** Its settings, saved scans and log stay on your
  Mac, and any record goes only where you say. Only you can read them.

## More

| Page | Covers |
|---|---|
| [Using midden](docs/using-midden.md) | Every click and shortcut, what the sizes mean, what it keeps, and checking a backup against a drive that has failed |
| [Working on midden](docs/development.md) | Building and testing it, and the demo |
| [How SpaceMonger works](docs/how-spacemonger-works.md) | The original's design, and what midden does differently |
| [Changelog](CHANGELOG.md) | What changed in each version |

## Credit

midden follows the layout method of
[SpaceMonger v1](https://github.com/seanofw/spacemonger1) by Sean Werkema, but
is written from scratch and shares no code with it.

Made by Paul Healey: there is more about midden, and my other apps, at
[paulhealey.io](https://paulhealey.io/projects/midden/). [MIT licence](LICENSE).
